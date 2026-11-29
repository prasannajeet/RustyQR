#!/usr/bin/env bash
#
# Downloads the URL risk model pinned in ml/quishing/model.lock.json and puts it where the apps load it:
#   composeApp/src/commonMain/composeResources/files/model/   (Android and iOS)
#   web/rust-demo/model/                                      (the web demo)
# Both folders are gitignored. Each file is checked against the SHA-256 in the lock file before it's moved into place,
# so a failed or tampered download changes nothing. Running it again when everything matches changes nothing either.
#
# The script doesn't know the model's format. It downloads whatever files the lock file lists and writes their names
# to files.txt, and the threshold to threshold.txt. The apps hand every listed file to the model, which takes the ones
# it needs, so a model in another format needs no change here.
#
# Usage:
#   scripts/fetch-model.sh            # download what's missing or out of date
#   scripts/fetch-model.sh --check    # download nothing; exit 1 unless every file is in place and matches
#
# Environment variables (both optional):
#   HF_TOKEN                 sent only if set, for a private model repo. Never written anywhere.
#   RUSTYQR_MODEL_BASE_URL   a mirror to download from instead of https://huggingface.co
#
# Needs bash, curl, python3 (to read the lock file) and shasum or sha256sum.
#
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LOCK="$REPO_ROOT/ml/quishing/model.lock.json"
BASE_URL="${RUSTYQR_MODEL_BASE_URL:-https://huggingface.co}"
CHECK=false

while (($# > 0)); do
    case "$1" in
        --check) CHECK=true ;;
        --root) REPO_ROOT="$2"; shift ;;  # for scripts/test-fetch-model.sh
        --lock) LOCK="$2"; shift ;;       # for scripts/test-fetch-model.sh
        --help|-h) sed -n '2,/^set -euo/p' "$0" | sed '$d' | sed 's/^#//; s/^ //'; exit 0 ;;
        *) echo "unknown flag: $1" >&2; exit 2 ;;
    esac
    shift
done

DESTINATIONS=(
    "$REPO_ROOT/composeApp/src/commonMain/composeResources/files/model"
    "$REPO_ROOT/web/rust-demo/model"
)

if [[ ! -f "$LOCK" ]]; then
    echo "No model is pinned yet ($LOCK is missing), so there is nothing to fetch."
    echo "The apps build and run without the risk check until ml/quishing/publish.py writes that file."
    exit 0
fi

sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    else
        shasum -a 256 "$1" | awk '{print $1}'
    fi
}

# Reads the lock file and prints one "name sha256" line per file, then "threshold <value>" and "url <repo>/resolve/<rev>".
# It refuses anything unexpected, so a bad lock file can't name another path or point at a moving branch.
# (A function rather than a heredoc inside $(...), which macOS's bash 3.2 can misparse.)
read_lock() {
    python3 - "$LOCK" <<'PY'
import json, re, sys
lock = json.load(open(sys.argv[1]))
reserved = {"threshold.txt", "files.txt"}  # written by this script
if not re.fullmatch(r"[A-Za-z0-9][\w.-]*/[\w.-]+", lock["repo_id"]):
    sys.exit(f"bad repo_id in lock file: {lock['repo_id']!r}")
if not re.fullmatch(r"[0-9a-f]{40}", lock["revision"]):
    sys.exit(f"revision must be a 40-character commit hash, got {lock['revision']!r}")
if not lock["files"]:
    sys.exit("lock file lists no model files")
for name in lock["files"]:
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", name) or name in reserved:
        sys.exit(f"bad model file name in lock file: {name!r} (plain file names only, not {sorted(reserved)})")
threshold = float(lock["threshold"])
if not 0.0 <= threshold <= 1.0:
    sys.exit(f"threshold must be between 0 and 1, got {threshold}")
for name in sorted(lock["files"]):
    digest = lock["files"][name]["sha256"]
    if not re.fullmatch(r"[0-9a-f]{64}", digest):
        sys.exit(f"bad sha256 for {name}: {digest!r}")
    print(name, digest)
print("threshold", repr(threshold))
print("url", f"{lock['repo_id']}/resolve/{lock['revision']}")
PY
}
LOCK_LINES="$(read_lock)"

NAMES=()
HASHES=()
THRESHOLD=""
RESOLVE=""
while read -r key value; do
    case "$key" in
        threshold) THRESHOLD="$value" ;;
        url) RESOLVE="$value" ;;
        *) NAMES+=("$key"); HASHES+=("$value") ;;
    esac
done <<<"$LOCK_LINES"

# True if every destination already holds the file with the expected hash.
in_place() {
    local name="$1" expected="$2" dest
    for dest in "${DESTINATIONS[@]}"; do
        [[ -f "$dest/$name" && "$(sha256 "$dest/$name")" == "$expected" ]] || return 1
    done
}

# The two small files this script writes: the threshold and the list of model files, one name per line.
FILE_LIST="$(printf '%s\n' "${NAMES[@]}")"

# True if every destination already holds file $1 with exactly the text $2.
text_in_place() {
    local name="$1" text="$2" dest
    for dest in "${DESTINATIONS[@]}"; do
        [[ -f "$dest/$name" && "$(cat "$dest/$name")" == "$text" ]] || return 1
    done
}

notes_in_place() {
    text_in_place threshold.txt "$THRESHOLD" && text_in_place files.txt "$FILE_LIST"
}

STALE=()
for i in "${!NAMES[@]}"; do
    in_place "${NAMES[$i]}" "${HASHES[$i]}" || STALE+=("$i")
done

if ((${#STALE[@]} == 0)) && notes_in_place; then
    echo "Risk model is up to date (${RESOLVE##*/})."
    exit 0
fi

# ${STALE[@]+"${STALE[@]}"} expands to nothing for an empty array, which bash 3.2 (macOS) otherwise rejects under set -u.
if $CHECK; then
    for i in ${STALE[@]+"${STALE[@]}"}; do echo "missing or out of date: ${NAMES[$i]}" >&2; done
    text_in_place threshold.txt "$THRESHOLD" || echo "missing or out of date: threshold.txt" >&2
    text_in_place files.txt "$FILE_LIST" || echo "missing or out of date: files.txt" >&2
    echo "Run scripts/fetch-model.sh to download the pinned model." >&2
    exit 1
fi

STAGING="$(mktemp -d)"
trap 'rm -rf "$STAGING"' EXIT

# The token goes to curl on stdin, so it never appears in the process list or in shell history.
download() {
    local url="$1" out="$2"
    if [[ -n "${HF_TOKEN:-}" ]]; then
        printf 'Authorization: Bearer %s\n' "$HF_TOKEN" | curl -fsSL --retry 3 -H @- -o "$out" "$url"
    else
        curl -fsSL --retry 3 -o "$out" "$url"
    fi
}

for i in ${STALE[@]+"${STALE[@]}"}; do
    name="${NAMES[$i]}"
    expected="${HASHES[$i]}"
    echo "Downloading $name"
    if ! download "$BASE_URL/$RESOLVE/$name" "$STAGING/$name"; then
        echo "Download failed: $BASE_URL/$RESOLVE/$name. Nothing was changed." >&2
        exit 1
    fi
    actual="$(sha256 "$STAGING/$name")"
    if [[ "$actual" != "$expected" ]]; then
        echo "$name: SHA-256 is $actual, the lock file expects $expected. Nothing was changed." >&2
        exit 1
    fi
done
printf '%s' "$THRESHOLD" >"$STAGING/threshold.txt"
printf '%s\n' "$FILE_LIST" >"$STAGING/files.txt"

# Everything is verified, so install it. Each file is copied next to its target and renamed over it, so an app build
# never sees half a file.
for dest in "${DESTINATIONS[@]}"; do
    mkdir -p "$dest"
    for i in ${STALE[@]+"${STALE[@]}"}; do
        cp "$STAGING/${NAMES[$i]}" "$dest/.${NAMES[$i]}.partial"
        mv -f "$dest/.${NAMES[$i]}.partial" "$dest/${NAMES[$i]}"
    done
    for note in threshold.txt files.txt; do
        cp "$STAGING/$note" "$dest/.$note.partial"
        mv -f "$dest/.$note.partial" "$dest/$note"
    done
done
echo "Risk model ${RESOLVE##*/} is in place in ${#DESTINATIONS[@]} folders."
