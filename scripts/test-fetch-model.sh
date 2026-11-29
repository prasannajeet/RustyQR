#!/usr/bin/env bash
#
# Tests scripts/fetch-model.sh against a local web server, in a throwaway folder. Needs no network and no token.
#
# Usage: scripts/test-fetch-model.sh
#
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FETCH="$REPO_ROOT/scripts/fetch-model.sh"
WORK="$(mktemp -d)"
SERVER_PID=""
cleanup() {
    [[ -n "$SERVER_PID" ]] && kill "$SERVER_PID" 2>/dev/null || true
    rm -rf "$WORK"
}
trap cleanup EXIT

PASSED=0
pass() { echo "  ok  $1"; PASSED=$((PASSED + 1)); }
die() { echo "  FAIL $1" >&2; exit 1; }

sha256() {
    if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | awk '{print $1}'; else shasum -a 256 "$1" | awk '{print $1}'; fi
}

REVISION="0123456789abcdef0123456789abcdef01234567"
SERVED="$WORK/served/me/risk/resolve/$REVISION"
ROOT="$WORK/repo"
LOCK="$WORK/model.lock.json"
mkdir -p "$SERVED" "$ROOT"
printf 'weights' >"$SERVED/model.safetensors"
printf '{"tokenizer": 1}' >"$SERVED/tokenizer.json"
printf '{"config": 1}' >"$SERVED/config.json"

write_lock() {  # $1 = revision, $2 = sha256 to use for config.json (default: the real one)
    local config_sha="${2:-$(sha256 "$SERVED/config.json")}"
    cat >"$LOCK" <<EOF
{
  "repo_id": "me/risk",
  "revision": "$1",
  "threshold": 0.875,
  "files": {
    "model.safetensors": {"sha256": "$(sha256 "$SERVED/model.safetensors")", "size": 7},
    "tokenizer.json": {"sha256": "$(sha256 "$SERVED/tokenizer.json")", "size": 16},
    "config.json": {"sha256": "$config_sha", "size": 13}
  }
}
EOF
}

# A web server that serves $WORK/served and records the Authorization header of each request.
cat >"$WORK/server.py" <<'PY'
import functools, http.server, sys
root, log = sys.argv[1], sys.argv[2]
class Handler(http.server.SimpleHTTPRequestHandler):
    def do_GET(self):
        with open(log, "a") as f:
            f.write(f"{self.headers.get('Authorization', '-')}\n")
        super().do_GET()
    def log_message(self, *args):
        pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Handler, directory=root))
print(server.server_address[1], flush=True)
server.serve_forever()
PY
python3 "$WORK/server.py" "$WORK/served" "$WORK/requests.log" >"$WORK/port" &
SERVER_PID=$!
for _ in $(seq 50); do [[ -s "$WORK/port" ]] && break; sleep 0.1; done
PORT="$(cat "$WORK/port")"
export RUSTYQR_MODEL_BASE_URL="http://127.0.0.1:$PORT"
unset HF_TOKEN

COMPOSE="$ROOT/composeApp/src/commonMain/composeResources/files/model"
WEB="$ROOT/web/rust-demo/model"
fetch() { "$FETCH" --root "$ROOT" --lock "$LOCK" "$@"; }
# Every file with its size and modification time (GNU ls, else BSD ls on macOS), to prove a run changed nothing.
snapshot() {
    (
        cd "$ROOT" || exit 1
        if ls --time-style=full-iso . >/dev/null 2>&1; then
            find . -type f -exec ls -l --time-style=full-iso {} +
        else
            find . -type f -exec ls -lT {} +
        fi
    ) | sort
}

echo "fetch-model.sh"

if fetch >/dev/null; then pass "no lock file: nothing to do, exit 0"; else die "no lock file should exit 0"; fi

write_lock "$REVISION"
fetch >/dev/null
for dest in "$COMPOSE" "$WEB"; do
    for name in model.safetensors tokenizer.json config.json; do
        cmp -s "$SERVED/$name" "$dest/$name" || die "$dest/$name was not installed"
    done
    [[ "$(cat "$dest/threshold.txt")" == "0.875" ]] || die "$dest/threshold.txt is wrong"
    [[ "$(cat "$dest/files.txt")" == $'config.json\nmodel.safetensors\ntokenizer.json' ]] || die "$dest/files.txt is wrong"
done
pass "first run installs the files, threshold.txt and files.txt in both folders"
if grep -q Bearer "$WORK/requests.log"; then die "sent an Authorization header without HF_TOKEN"; fi
pass "no Authorization header without HF_TOKEN"

before="$(snapshot)"
: >"$WORK/requests.log"
output="$(fetch)"
[[ "$output" == *"up to date"* ]] || die "second run should say up to date, said: $output"
[[ ! -s "$WORK/requests.log" ]] || die "second run downloaded again"
[[ "$(snapshot)" == "$before" ]] || die "second run changed files"
pass "second run downloads nothing and changes nothing"

if fetch --check >/dev/null; then pass "--check passes when everything is in place"; else die "--check should pass"; fi

rm "$COMPOSE/files.txt"
if fetch --check >/dev/null 2>&1; then die "--check should fail with files.txt missing"; fi
fetch >/dev/null
rm "$WEB/tokenizer.json"
if fetch --check >/dev/null 2>&1; then die "--check should fail with a file missing"; fi
[[ ! -f "$WEB/tokenizer.json" ]] || die "--check must not download"
pass "--check fails on a missing file and downloads nothing"
fetch >/dev/null
cmp -s "$SERVED/tokenizer.json" "$WEB/tokenizer.json" || die "missing file was not restored"
pass "a missing file is downloaded again"

write_lock "$REVISION" "0000000000000000000000000000000000000000000000000000000000000000"
rm "$COMPOSE/config.json"
before="$(snapshot)"
if fetch >/dev/null 2>"$WORK/err"; then die "a wrong checksum should fail"; fi
grep -q "SHA-256" "$WORK/err" || die "the error should name the checksum: $(cat "$WORK/err")"
[[ "$(snapshot)" == "$before" ]] || die "a wrong checksum changed files"
[[ -z "$(find "$ROOT" -name '.*.partial')" ]] || die "partial files were left behind"
pass "a wrong checksum exits non-zero and changes nothing"

write_lock "main"
if fetch >/dev/null 2>"$WORK/err"; then die "a branch name as revision should be refused"; fi
grep -q "commit hash" "$WORK/err" || die "the error should ask for a commit hash"
pass "a branch name instead of a commit hash is refused"

write_lock "$REVISION"
python3 - "$LOCK" <<'PY'
import json, sys
lock = json.load(open(sys.argv[1]))
lock["files"]["../../evil"] = lock["files"]["config.json"]
json.dump(lock, open(sys.argv[1], "w"))
PY
if fetch >/dev/null 2>&1; then die "a file name with a path in it should be refused"; fi
pass "a file name with a path in it is refused"

# Each of these names is served with a matching checksum, so only the name check can refuse it.
for name in threshold.txt files.txt .hidden; do
    printf 'payload' >"$SERVED/$name"
    write_lock "$REVISION"
    python3 - "$LOCK" "$name" "$(sha256 "$SERVED/$name")" <<'PY'
import json, sys
lock = json.load(open(sys.argv[1]))
lock["files"][sys.argv[2]] = {"sha256": sys.argv[3], "size": 7}
json.dump(lock, open(sys.argv[1], "w"))
PY
    if fetch >/dev/null 2>&1; then die "the file name $name should be refused"; fi
done
pass "names the script writes itself, and hidden files, are refused"

printf 'vocabulary' >"$SERVED/vocab.txt"
write_lock "$REVISION"
python3 - "$LOCK" "$(sha256 "$SERVED/vocab.txt")" <<'PY'
import json, sys
lock = json.load(open(sys.argv[1]))
lock["files"]["vocab.txt"] = {"sha256": sys.argv[2], "size": 10}
json.dump(lock, open(sys.argv[1], "w"))
PY
fetch >/dev/null
cmp -s "$SERVED/vocab.txt" "$WEB/vocab.txt" || die "an extra model file was not installed"
[[ "$(cat "$WEB/files.txt")" == $'config.json\nmodel.safetensors\ntokenizer.json\nvocab.txt' ]] \
    || die "files.txt does not list the extra file: $(cat "$WEB/files.txt")"
pass "any file the lock lists is installed and listed, so another model format needs no change here"

write_lock "$REVISION"
rm -rf "$COMPOSE" "$WEB"
: >"$WORK/requests.log"
HF_TOKEN="hf_secret" fetch >/dev/null
grep -qx "Bearer hf_secret" "$WORK/requests.log" || die "HF_TOKEN was not sent"
grep -rq "hf_secret" "$ROOT" && die "HF_TOKEN was written to disk"
pass "HF_TOKEN is sent as a bearer token and written nowhere"

echo "$PASSED passed"
