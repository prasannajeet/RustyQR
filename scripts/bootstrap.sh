#!/usr/bin/env bash
#
# Rusty-QR developer onboarding — checks (and optionally installs) every tool
# required to build the project on Android and iOS, and downloads the URL risk model.
# Run this once after cloning.
#
# Usage:
#   scripts/bootstrap.sh              # check, prompt to auto-install missing tools
#   scripts/bootstrap.sh --check      # report only, never install, non-zero exit if anything missing
#   scripts/bootstrap.sh --yes        # non-interactive, auto-install everything possible
#   scripts/bootstrap.sh --with-wasm  # also require the WebAssembly tools (wasm32 target, wasm-pack);
#                                     # without it they are optional and a missing one only prints a warning.
#
# Flags combine, e.g. --check --with-wasm.
#
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"

MODE="interactive"
WITH_WASM=false
for arg in "$@"; do
    case "$arg" in
        --check) MODE="check" ;;
        --yes|-y) MODE="yes" ;;
        --with-wasm) WITH_WASM=true ;;
        --help|-h)
            sed -n '2,/^set -euo/p' "$0" | sed '$d' | sed 's/^#//; s/^ //'
            exit 0
            ;;
        *) echo "unknown flag: $arg" >&2; exit 2 ;;
    esac
done

# rustup's rustc/cargo proxies download the pinned toolchain on first use. This script only reports, and installs
# through maybe_install, so switch that off. Run from the repo root so every rustup call sees rust-toolchain.toml.
export RUSTUP_AUTO_INSTALL=0
cd "$REPO_ROOT"

# ---------------------------------------------------------------------------
# Output helpers
# ---------------------------------------------------------------------------
if [[ -t 1 ]]; then
    BOLD="$(tput bold 2>/dev/null || true)"
    DIM="$(tput dim 2>/dev/null || true)"
    RED="$(tput setaf 1 2>/dev/null || true)"
    GREEN="$(tput setaf 2 2>/dev/null || true)"
    YELLOW="$(tput setaf 3 2>/dev/null || true)"
    BLUE="$(tput setaf 4 2>/dev/null || true)"
    RESET="$(tput sgr0 2>/dev/null || true)"
else
    BOLD=""; DIM=""; RED=""; GREEN=""; YELLOW=""; BLUE=""; RESET=""
fi

OK=()
MISSING=()
INSTALLED=()
SKIPPED=()
OPTIONAL_MISSING=()

section() { echo "${BOLD}${BLUE}▸ $1${RESET}"; }
pass()    { echo "  ${GREEN}✓${RESET} $1"; OK+=("$1"); }
fail()    { echo "  ${RED}✗${RESET} $1"; MISSING+=("$1"); }
warn()    { echo "  ${YELLOW}!${RESET} $1"; }
installed() { echo "  ${GREEN}↓ installed${RESET} $1"; INSTALLED+=("$1"); }
optional() { echo "  ${YELLOW}!${RESET} optional: $1"; OPTIONAL_MISSING+=("$2"); }
skipped() { echo "  ${DIM}- skipped${RESET} $1"; SKIPPED+=("$1"); }

# ---------------------------------------------------------------------------
# Platform detection
# ---------------------------------------------------------------------------
UNAME="$(uname -s)"
IS_MACOS=false
IS_LINUX=false
case "$UNAME" in
    Darwin) IS_MACOS=true ;;
    Linux)  IS_LINUX=true ;;
    *) echo "${RED}Unsupported host OS: $UNAME${RESET}" >&2; exit 1 ;;
esac

echo "${BOLD}Rusty-QR bootstrap${RESET} — host: $UNAME, mode: $MODE"
echo

# ---------------------------------------------------------------------------
# Install-prompt helper
# ---------------------------------------------------------------------------
# $1 = human name, $2 = install command (string)
# Call it right after the matching `fail`: a successful install takes that entry back out of MISSING. Callers append
# `|| true`, which switches `set -e` off in here, so the install command's exit status is checked explicitly.
# The command runs in `bash -c` WITHOUT pipefail, so a pipeline reports only its last stage's status (a failed
# `curl | sh` runs sh on an empty script and "succeeds"). Commands that download a script must save it to a temp file
# first and run it afterwards, as the rustup install does. pipefail is deliberately not enabled here: a command such
# as `claude plugin marketplace list | grep -q` would then fail on SIGPIPE when grep exits early.
run_install() {
    local name="$1"
    local cmd="$2"
    echo "  ${DIM}→ $cmd${RESET}"
    if bash -c "$cmd"; then
        installed "$name"
        unset "MISSING[$((${#MISSING[@]} - 1))]"
        return 0
    fi
    warn "installing $name failed: $cmd"
    return 1
}

maybe_install() {
    local name="$1"
    local cmd="$2"
    case "$MODE" in
        check) return 1 ;;
        yes) run_install "$name" "$cmd" ;;
        interactive)
            read -r -p "  install $name now? [Y/n] " reply
            if [[ -z "$reply" || "$reply" =~ ^[Yy]$ ]]; then
                run_install "$name" "$cmd"
            else
                skipped "$name"
                return 1
            fi
            ;;
    esac
}

# ---------------------------------------------------------------------------
# Homebrew (macOS only) — prereq for several other tools
# ---------------------------------------------------------------------------
if $IS_MACOS; then
    section "Homebrew"
    if command -v brew &>/dev/null; then
        # Capture first, then take the first line: `cmd | head -1` can die of SIGPIPE under pipefail.
        BREW_OUT="$(brew --version 2>/dev/null || true)"
        pass "brew $(awk 'NR == 1 {print $2}' <<<"$BREW_OUT")"
    else
        fail "Homebrew not installed"
        warn "Install manually: /bin/bash -c \"\$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)\""
        warn "Cannot auto-install Homebrew (requires sudo + manual PATH setup). Re-run after installing."
    fi
    echo
fi

# ---------------------------------------------------------------------------
# Rust toolchain
# ---------------------------------------------------------------------------
section "Rust toolchain"
# rust-toolchain.toml pins the toolchain; rustup applies it from the repo root (where this script runs).
PINNED_RUST=""
if [[ -f "$REPO_ROOT/rust-toolchain.toml" ]]; then
    PINNED_RUST="$(awk -F'"' '/^channel[[:space:]]*=/ {print $2}' "$REPO_ROOT/rust-toolchain.toml")"
fi
if [[ -z "$PINNED_RUST" ]]; then
    fail "rust-toolchain.toml is missing or has no channel"
    warn "Restore rust-toolchain.toml at the repo root: it pins the Rust version for Gradle, Xcode, wasm-pack and CI."
elif ! command -v rustup &>/dev/null; then
    if command -v rustc &>/dev/null; then
        fail "rustc at $(command -v rustc) is not managed by rustup, but rust-toolchain.toml needs rustup"
        warn "Install rustup (https://rustup.rs) and put ~/.cargo/bin before $(dirname "$(command -v rustc)") on PATH."
    else
        fail "rustup / cargo not installed"
        maybe_install "rustup" \
            'script="$(mktemp)" && curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs -o "$script" && sh "$script" -y; status=$?; rm -f "$script"; exit $status' \
            || true
        # What ~/.cargo/env does, without sourcing a file outside the repository.
        export PATH="$HOME/.cargo/bin:$PATH"
    fi
fi

if [[ -n "$PINNED_RUST" ]] && command -v rustup &>/dev/null; then
    if RUSTC_OUT="$(rustc --version 2>/dev/null)"; then
        ACTIVE_RUST="$(awk '{print $2}' <<<"$RUSTC_OUT")"
    else
        ACTIVE_RUST="none"
    fi
    if [[ "$ACTIVE_RUST" == "$PINNED_RUST" ]]; then
        pass "rustc $ACTIVE_RUST (pinned by rust-toolchain.toml)"
        CARGO_OUT="$(cargo --version 2>/dev/null || true)"
        pass "cargo $(awk '{print $2}' <<<"$CARGO_OUT")"
    elif [[ "$ACTIVE_RUST" == "none" ]]; then
        fail "rust $PINNED_RUST (pinned by rust-toolchain.toml) is not installed"
        maybe_install "rust $PINNED_RUST" "rustup toolchain install $PINNED_RUST" || true
    else
        fail "rustc $ACTIVE_RUST is active, but rust-toolchain.toml pins $PINNED_RUST"
        warn "Run: rustup toolchain install $PINNED_RUST; or unset RUSTUP_TOOLCHAIN / run 'rustup override unset'; rustc on PATH is $(command -v rustc)"
    fi
fi

# Android and WebAssembly Rust targets
if command -v rustup &>/dev/null; then
    ANDROID_TARGETS=(aarch64-linux-android armv7-linux-androideabi x86_64-linux-android)
    INSTALLED_TARGETS="$(rustup target list --installed 2>/dev/null || true)"
    for t in "${ANDROID_TARGETS[@]}"; do
        if grep -q "^$t$" <<<"$INSTALLED_TARGETS"; then
            pass "rust target $t"
        else
            fail "rust target $t missing"
            maybe_install "rust target $t" "rustup target add $t" || true
        fi
    done

    # wasm32-unknown-unknown is for rustySDK/crates/wasm (browser build); optional unless --with-wasm
    if grep -q "^wasm32-unknown-unknown$" <<<"$INSTALLED_TARGETS"; then
        pass "rust target wasm32-unknown-unknown"
    elif $WITH_WASM; then
        fail "rust target wasm32-unknown-unknown missing"
        maybe_install "rust target wasm32-unknown-unknown" "rustup target add wasm32-unknown-unknown" || true
    else
        optional "rust target wasm32-unknown-unknown missing (only the web demo needs it) — rustup target add wasm32-unknown-unknown" "rust target wasm32-unknown-unknown"
    fi

    # iOS Rust targets — macOS only
    if $IS_MACOS; then
        IOS_TARGETS=(aarch64-apple-ios aarch64-apple-ios-sim)
        for t in "${IOS_TARGETS[@]}"; do
            if grep -q "^$t$" <<<"$INSTALLED_TARGETS"; then
                pass "rust target $t"
            else
                fail "rust target $t missing"
                maybe_install "rust target $t" "rustup target add $t" || true
            fi
        done
    fi
fi

# wasm-pack packages rustySDK/crates/wasm. Capture first, then take the first line: a pipe into `head` can die of SIGPIPE under pipefail.
if WASM_PACK_OUT="$(wasm-pack --version 2>/dev/null)"; then
    pass "wasm-pack $(awk 'NR == 1 {print $2}' <<<"$WASM_PACK_OUT")"
elif $WITH_WASM; then
    fail "wasm-pack missing"
    maybe_install "wasm-pack" "cargo install wasm-pack --locked --version 0.15.1" || true
else
    optional "wasm-pack missing (only the web demo needs it) — cargo install wasm-pack --locked --version 0.15.1" "wasm-pack"
fi

# rust-analyzer — rustup ships a proxy that fails until the component is added,
# so run it rather than relying on `command -v`
if rust-analyzer --version &>/dev/null; then
    pass "rust-analyzer $(rust-analyzer --version 2>/dev/null | awk '{print $2}')"
else
    fail "rust-analyzer missing"
    maybe_install "rust-analyzer" "rustup component add rust-analyzer" || true
fi
echo

# ---------------------------------------------------------------------------
# JDK
# ---------------------------------------------------------------------------
section "Java (JDK 17+)"
if command -v java &>/dev/null; then
    JAVA_OUT="$(java -version 2>&1 || true)"
    JAVA_VER="$(awk -F\" 'NR == 1 {print $2}' <<<"$JAVA_OUT")"
    JAVA_MAJOR="$(echo "$JAVA_VER" | awk -F. '{ if ($1=="1") print $2; else print $1 }')"
    if [[ "$JAVA_MAJOR" =~ ^[0-9]+$ ]] && (( JAVA_MAJOR >= 17 )); then
        pass "java $JAVA_VER"
    else
        fail "java $JAVA_VER — need 17+ (Gradle 9 and AGP 9 require it)"
        if $IS_MACOS; then
            maybe_install "temurin JDK 21" "brew install --cask temurin@21" || true
        else
            warn "install OpenJDK 17+ via your distro package manager"
        fi
    fi
else
    fail "java not installed"
    if $IS_MACOS; then
        maybe_install "temurin JDK 21" "brew install --cask temurin@21" || true
    else
        warn "install OpenJDK 17+ via your distro package manager"
    fi
fi
echo

# ---------------------------------------------------------------------------
# Android SDK + NDK
# ---------------------------------------------------------------------------
section "Android SDK / NDK"
ANDROID_SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
SDK_FROM_FALLBACK=false
if [[ -z "$ANDROID_SDK" ]]; then
    if $IS_MACOS && [[ -d "$HOME/Library/Android/sdk" ]]; then
        ANDROID_SDK="$HOME/Library/Android/sdk"
    elif [[ -d "$HOME/Android/Sdk" ]]; then
        ANDROID_SDK="$HOME/Android/Sdk"
    fi
    [[ -n "$ANDROID_SDK" ]] && SDK_FROM_FALLBACK=true
fi

if [[ -n "$ANDROID_SDK" && -d "$ANDROID_SDK" ]]; then
    pass "Android SDK at $ANDROID_SDK"
    # Gradle does not look in the default install locations: it needs sdk.dir or an environment variable.
    if $SDK_FROM_FALLBACK && ! grep -qE '^[[:space:]]*sdk\.dir[[:space:]]*=' "$REPO_ROOT/local.properties" 2>/dev/null; then
        fail "Android SDK found only at the default location; Gradle needs sdk.dir or ANDROID_HOME"
        warn "Run: export ANDROID_HOME=\"$ANDROID_SDK\"   (or put sdk.dir=$ANDROID_SDK in local.properties)"
    fi
else
    fail "Android SDK not found"
    warn "Install Android Studio (https://developer.android.com/studio) then open SDK Manager to install platform-tools + an SDK."
fi

# The UniFFI Gradle plugin picks the newest installed NDK itself, so any NDK under the SDK works.
NDK_FOUND=""
for sdk in "${ANDROID_HOME:-}" "${ANDROID_SDK_ROOT:-}" "$ANDROID_SDK"; do
    if [[ -n "$sdk" && -d "$sdk/ndk" ]]; then
        NDK_LIST="$(ls "$sdk/ndk" 2>/dev/null | sort -V || true)"
        NDK_LATEST="$(tail -n 1 <<<"$NDK_LIST")"
        # A usable NDK has its LLVM toolchain; an empty or half-installed directory does not.
        if [[ -n "$NDK_LATEST" && -d "$sdk/ndk/$NDK_LATEST/toolchains/llvm/prebuilt" ]]; then
            NDK_FOUND="$sdk/ndk/$NDK_LATEST"
            break
        fi
    fi
done
if [[ -n "$NDK_FOUND" ]]; then
    pass "Android NDK at $NDK_FOUND"
else
    fail "Android NDK not found"
    warn "Install via Android Studio → SDK Manager → SDK Tools → NDK (Side by side)"
fi
echo

# ---------------------------------------------------------------------------
# iOS toolchain — macOS only
# ---------------------------------------------------------------------------
if $IS_MACOS; then
    section "iOS toolchain"

    if command -v xcodebuild &>/dev/null; then
        # Capture first, then take the first line: `xcodebuild -version | head -1` can die of SIGPIPE under pipefail.
        XCODE_OUT="$(xcodebuild -version 2>/dev/null || true)"
        XCODE_VER="$(awk 'NR == 1 {print $2}' <<<"$XCODE_OUT")"
        pass "Xcode $XCODE_VER"
        if [[ "$XCODE_VER" != 26.* ]]; then
            warn "project pins Xcode 26.x — you have $XCODE_VER; builds may drift"
        fi
    else
        fail "Xcode not installed"
        warn "Install Xcode 26.x from the Mac App Store, then run: sudo xcode-select --install"
    fi

    for tool in xcodegen swiftlint swiftformat; do
        if command -v "$tool" &>/dev/null; then
            TOOL_OUT="$("$tool" --version 2>/dev/null || true)"
            pass "$tool $(awk 'NR == 1 {print}' <<<"$TOOL_OUT")"
        else
            fail "$tool missing"
            if command -v brew &>/dev/null; then
                maybe_install "$tool" "brew install $tool" || true
            else
                warn "install Homebrew first, then: brew install $tool"
            fi
        fi
    done
    echo
else
    section "iOS toolchain"
    skipped "iOS build requires macOS — skipping Xcode / xcodegen / swiftlint / swiftformat checks"
    echo
fi

# ---------------------------------------------------------------------------
# URL risk model — downloaded, never committed (scripts/fetch-model.sh)
# ---------------------------------------------------------------------------
section "URL risk model"
if [[ ! -f "$REPO_ROOT/ml/quishing/model.lock.json" ]]; then
    skipped "no model pinned yet (ml/quishing/model.lock.json); the apps build without the risk check"
elif "$REPO_ROOT/scripts/fetch-model.sh" --check >/dev/null 2>&1; then
    pass "risk model in place"
else
    fail "risk model not downloaded"
    maybe_install "risk model" "\"$REPO_ROOT/scripts/fetch-model.sh\"" || true
fi
echo

# ---------------------------------------------------------------------------
# Claude Code — rust-analyzer LSP plugin (enabled in .claude/settings.json)
# ---------------------------------------------------------------------------
section "Claude Code"
CLAUDE_PLUGIN="rust-analyzer-lsp@claude-plugins-official"
if command -v claude &>/dev/null; then
    # Project-scope plugins resolve from the working directory, so run from the repo root
    pushd "$REPO_ROOT" >/dev/null
    CLAUDE_PLUGINS="$(claude plugin list 2>/dev/null || true)"
    if grep -qF "$CLAUDE_PLUGIN" <<<"$CLAUDE_PLUGINS"; then
        pass "claude plugin $CLAUDE_PLUGIN"
    else
        fail "claude plugin $CLAUDE_PLUGIN missing"
        maybe_install "claude plugin $CLAUDE_PLUGIN" \
            "{ claude plugin marketplace list | grep -q claude-plugins-official || claude plugin marketplace add anthropics/claude-plugins-official; } && claude plugin install $CLAUDE_PLUGIN --scope project" \
            || true
    fi
    popd >/dev/null
else
    warn "claude command not installed — install Claude Code, then re-run to check $CLAUDE_PLUGIN"
    skipped "claude plugin $CLAUDE_PLUGIN"
fi
echo

# ---------------------------------------------------------------------------
# Summary
# ---------------------------------------------------------------------------
echo "${BOLD}Summary${RESET}"
echo "  ${GREEN}✓ ${#OK[@]}${RESET} ready · ${GREEN}↓ ${#INSTALLED[@]}${RESET} installed · ${YELLOW}- ${#SKIPPED[@]}${RESET} skipped · ${RED}✗ ${#MISSING[@]}${RESET} still missing · ${YELLOW}! ${#OPTIONAL_MISSING[@]}${RESET} optional missing"
echo

if (( ${#MISSING[@]} > 0 )); then
    echo "${RED}${BOLD}Still missing:${RESET}"
    for m in "${MISSING[@]}"; do echo "  - $m"; done
    echo
    echo "Re-run after resolving, or run with ${BOLD}--yes${RESET} to auto-install everything possible."
    exit 1
fi

if (( ${#OPTIONAL_MISSING[@]} > 0 )); then
    echo "${GREEN}${BOLD}Ready for Android and iOS.${RESET} ${YELLOW}${#OPTIONAL_MISSING[@]} optional tool(s) missing${RESET} (web demo only; --with-wasm requires them):"
    for m in "${OPTIONAL_MISSING[@]}"; do echo "  - $m"; done
else
    echo "${GREEN}${BOLD}All set.${RESET}"
fi
echo "Build with:"
echo "  ./gradlew :androidApp:assembleDebug                  # Android (Gradle builds Rust and the bindings)"
if $IS_MACOS; then
    echo "  ./gradlew generateXcodeProject                   # iOS: then build iosApp/iosApp.xcodeproj in Xcode"
fi
