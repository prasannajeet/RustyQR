<div align="center">

# Rusty-QR

### QR Scanner/Generator app for Android and iOS - powered by a Rust based logic for encoding/decoding

<p>
  <img alt="Kotlin" src="https://img.shields.io/badge/Kotlin-2.4.0-7F52FF?logo=kotlin&logoColor=white" />
  <img alt="Compose Multiplatform" src="https://img.shields.io/badge/Compose%20Multiplatform-1.12.2-4285F4?logo=jetpackcompose&logoColor=white" />
  <img alt="Rust" src="https://img.shields.io/badge/Rust-edition%202021-CE422B?logo=rust&logoColor=white" />
  <img alt="UniFFI" src="https://img.shields.io/badge/UniFFI-0.32-3B6FE0" />
  <img alt="Android" src="https://img.shields.io/badge/Android-minSdk%2029-3DDC84?logo=android&logoColor=white" />
  <img alt="iOS" src="https://img.shields.io/badge/iOS-AVFoundation-000000?logo=apple&logoColor=white" />
  <img alt="License" src="https://img.shields.io/badge/license-MIT-blue" />
</p>

<p><b>One Rust core · Two native apps</b></p>

<sub>QR generation and live camera scanning. <code>rusty-qr-core</code> crate holds every QR rule, with the QR and image libraries behind its ports; auto-generated Kotlin bindings wire it to a single Compose Multiplatform UI that renders identically on both platforms.</sub>

<br/><br/>

<a href="docs/ARCHITECTURE.md"><b>Deep dive: how Rust core powers the two apps' functionality →</b></a>
<br/><sub>Full build pipeline in <a href="docs/ARCHITECTURE.md"><code>docs/ARCHITECTURE.md</code></a></sub>

</div>

---

## Screenshots

<div align="center">

<table>
  <tr>
    <td align="center" width="33%">
      <img src="screenshots/android/scan-idle.png" alt="Scan tab in idle state — centered Start Scanning button, no camera feed, no permission prompt" width="260" />
      <br/><sub><b>Scaning Screen</b><br/>Camera cold until the user taps Start Scanning. No battery/CPU cost on tab open.</sub>
    </td>
    <td align="center" width="33%">
      <img src="screenshots/android/generate-input.png" alt="Generate tab with text input and primary Generate QR Code CTA" width="260" />
      <br/><sub><b>Generate Screen — Input</b><br/>Enter any text; Rust encoder renders a PNG in real time.</sub>
    </td>
    <td align="center" width="33%">
      <img src="screenshots/android/generate-result.png" alt="Generated QR code with Share and Save actions" width="260" />
      <br/><sub><b>Generate Screen — Result</b><br/>Share-sheet export and save-to-gallery wired through platform bridges.</sub>
    </td>
  </tr>
</table>

<sub>Android · Material 3 dark theme · captured on Pixel-class device</sub>

</div>

---

## What does the project do

Mobile teams writing cross-platform features often maintain the same logic in two languages. This
leads to subtle behavioural drift, double the bug surface, and double the maintenance burden.
Rusty-QR demonstrates a different approach: **write the low-level logic once in Rust, compile to
native libraries, and auto-generate idiomatic Kotlin bindings** via Mozilla's UniFFI.

The result is a single source of truth for QR encoding and decoding that both platforms share, with
native performance, compile-time memory safety, and a single Compose UI rendered identically on
both platforms.

---

## Features

### QR Code Generation

Enter text, get a PNG rendered in real time. The Rust encoder supports four error
correction levels (Low, Medium, Quartile, High) trading density for damage resilience. Result card
offers share-sheet export and save-to-gallery.

### QR Code Scanning (Saved Images) - on Roadmap for v1.1

Decode QR codes from PNG or JPEG bytes picked from the photo library. Both platforms share the same
Rust decode path.

### Live Camera Scanning

Live camera scanner decodes QR codes from the device camera feed. Camera frames are passed directly
to Rust as raw grayscale (Y-plane) buffers — no image encoding overhead. Decoding a 256 × 256
synthetic frame takes about 2.2 ms on Apple Silicon (Criterion benchmark,
[`rustySDK/BENCHMARKS.md`](rustySDK/BENCHMARKS.md)); on-device figures are pending. The Scan tab opens in an **idle** state — no camera feed, no permission prompt —
with a centered **Start Scanning** button. Tapping the button requests camera permission (first time)
or re-checks status, then activates the preview and frame analyzer. The first decode opens the
result sheet, and `ScanViewModel` ignores further decodes while it is open; the frame analyzer reads
the latest `isScanning` through `FrameDispatcher`.

### Scan Result Sheet

A successful decode surfaces a `ModalBottomSheet` with the decoded content, a content-type badge
(URL vs TEXT), and actions: **Open in Browser** (for URLs), **Copy** to clipboard, and **Scan
Again**. Dismissing the sheet (swipe or Scan Again) returns the screen to idle so the camera stays
cold until the user explicitly taps Start Scanning again — no background battery/CPU cost.

### Phishing warning on scanned links

When a scanned URL looks like a phishing link, the result sheet shows a warning above it. A small BERT model scores
the URL on the phone, through Candle in the Rust core, so the link never leaves the device. The sheet opens straight
away and the warning appears when the score is ready. Below the threshold the sheet looks exactly as it did before:
the app never calls a link safe. A build without the model (see `scripts/fetch-model.sh`) simply shows no warnings.
How the model is trained and published is in [`ml/quishing/`](ml/quishing/README.md).

### Localization

UI ships in **three languages**: English (default), French (Canada), and Spanish. Strings live in
Compose Multiplatform resource bundles under `composeApp/src/commonMain/composeResources/`
(`values/`, `values-fr-rCA/`, `values-es/`) and are shared by Android and iOS from a single source.
ViewModels emit `UiText` (sealed type wrapping either a raw string or a `StringResource`) so locale
resolution stays in the composable layer and user-facing copy is never hardcoded in business logic.

### Shared Compose UI

Every screen — scan, generate, result sheet — is Compose Multiplatform and lives in `commonMain`.
The iOS app hosts this Compose UI inside a single `UIViewControllerRepresentable` wrapper. No
duplicate SwiftUI screens; the only platform-specific code is the hardware bridges (camera,
clipboard, haptics, share sheet, URL open).

---

## How to get setup

Steps to clone, build, and run on Android and iOS — in order.

### 1. Install platform IDEs

- **Android**: install [Android Studio](https://developer.android.com/studio), then open SDK
  Manager → install platform-tools, an SDK platform (API 37), and SDK Tools → NDK (Side by side).
  Gradle must find the SDK: export `ANDROID_HOME` (for example
  `export ANDROID_HOME="$HOME/Library/Android/sdk"` on macOS) or put `sdk.dir=<path>` in
  `local.properties`. The UniFFI Gradle plugin uses the newest NDK under `<sdk>/ndk`; no NDK
  environment variable is needed.
- **iOS** (macOS only): install Xcode 26.x from the Mac App Store, then run
  `sudo xcode-select --install`. The app requires iOS 18.5 or later (`deploymentTarget` in
  `iosApp/project.yml`).

### 2. Clone the repo

```bash
git clone <repo-url>
cd Rusty-QR
```

### 3. Run the bootstrap script

Verifies (and optionally installs) every remaining tool: Rust toolchain + Android/iOS
cross-compile targets, JDK 17+, the Android SDK and NDK, `xcodegen`, `swiftlint`, `swiftformat`. iOS
checks are skipped automatically on non-macOS hosts. Once a URL risk model is pinned in
`ml/quishing/model.lock.json`, it also downloads the model with `scripts/fetch-model.sh` (about 45 MB, checked by
SHA-256, never committed). Until then the apps build and run without the risk check.

```bash
./scripts/bootstrap.sh              # interactive — prompts to install anything missing
./scripts/bootstrap.sh --check      # report only, non-zero exit if anything missing (CI-friendly)
./scripts/bootstrap.sh --yes        # non-interactive, auto-install everything it can
./scripts/bootstrap.sh --with-wasm  # also require the WebAssembly tools (see "Web demo" below)
```

The `wasm32-unknown-unknown` Rust target and `wasm-pack` are only needed for the web demo. Without
`--with-wasm`, a missing one prints a warning with the install command and does not fail the check.
Flags combine, e.g. `--check --with-wasm`.

### 4. Build and run on Android

```bash
./gradlew :androidApp:assembleDebug
```

Gradle builds the Rust library for all three Android ABIs, generates the Kotlin bindings and
packages the APK. The first build also compiles the UniFFI Kotlin generator with `cargo install`,
which takes several minutes. Install the resulting APK from `androidApp/build/outputs/apk/debug/`
on an emulator or device.

> **Upgrading an old checkout?** Delete `composeApp/src/androidMain/jniLibs` and
> `composeApp/src/androidMain/kotlin/generated` if they exist. The previous build pipeline wrote
> them, and Gradle would package them next to the new output.

### 5. Build and run on iOS

```bash
./gradlew generateXcodeProject
```

This regenerates `iosApp.xcodeproj` from `project.yml`. Then **sync Gradle in Android Studio**
(File → Sync Project with Gradle Files) so the IDE picks up the Xcode project. Once sync
completes, the `iosApp` run configuration appears in the run-configurations dropdown — select it,
pick a simulator, and hit Run. Or open `iosApp/iosApp.xcodeproj` in Xcode and run the `iosApp`
scheme.

When Xcode builds the app (directly, or from `xcodebuild`), a pre-build script calls Gradle
(`:composeApp:embedAndSignAppleFrameworkForXcode`). When you run from Android Studio, the IDE sets
`OVERRIDE_KOTLIN_BUILD_IDE_SUPPORTED=YES`, the script exits early, and the IDE runs that Gradle task
itself. Gradle builds the Rust static library, generates
the bindings and links everything into the `ComposeApp` framework, so the first build takes several
minutes. Xcode passes `-PreleaseBuild=true` for every configuration except Debug.

For a **physical iOS device**, set your Team in Xcode → Signing & Capabilities (open
`iosApp/iosApp.xcodeproj` once), or export `TEAM_ID=<your_team_id>` in your shell rc and re-run
`./gradlew generateXcodeProject` to bake it into the generated project.

Deeper details on the build pipeline (Cargo runs, UniFFI binding generation, how each platform
loads the Rust library) live in the platform READMEs —
[`composeApp/src/androidMain/README.md`](composeApp/src/androidMain/README.md) for Android,
[`iosApp/README.md`](iosApp/README.md) for iOS, and
[`composeApp/README.md`](composeApp/README.md) for shared KMP conventions.

### Web demo (WebAssembly, optional)

`rustySDK/crates/wasm` compiles the same Rust core to WebAssembly with `wasm-bindgen`. It is not part
of the mobile apps. It exports three functions to JavaScript:

- `generatePng(content, size)` returns the PNG bytes of a QR code (`Uint8Array`).
- `decodeImage(bytes)` returns the text of the QR code in a PNG or JPEG.
- `libraryVersion()` returns the Rust core version.

Errors from the core arrive as JavaScript `Error` objects. This needs the `wasm32-unknown-unknown`
target and `wasm-pack` (`./scripts/bootstrap.sh --with-wasm` checks for both).

```bash
wasm-pack test --headless --chrome rustySDK/crates/wasm        # browser tests (needs Chrome)
wasm-pack build rustySDK/crates/wasm --target web --release    # writes rustySDK/crates/wasm/pkg/ (gitignored)
python3 -m http.server 8000                                    # from the repo root
```

Then open <http://localhost:8000/web/rust-demo/>. Serve the repo root over HTTP, not `file://`:
`web/rust-demo/main.js` imports the module from `../../rustySDK/crates/wasm/pkg/`, and browsers refuse
ES module imports from `file://` URLs.

### Environment variables

RustyQR needs no API keys to build, test or run, and the URL risk check runs on the device with no
network call. Any key or setting a script reads comes from an environment variable, never from a file in the
repo, and is listed here:

| Variable | Needed for | Required |
|---|---|---|
| `HF_TOKEN` | `ml/quishing/publish.py`, to upload a trained risk model to the Hugging Face Hub. Use a write token from your Hugging Face settings. Training and evaluating need no token. `scripts/fetch-model.sh` also sends it if it's set, which only matters if the model repo is private | Only to publish |
| `RUSTYQR_MODEL_BASE_URL` | `scripts/fetch-model.sh`, to download the risk model from a mirror instead of `https://huggingface.co`. The SHA-256 check still applies | No |
| `RUSTYQR_RISK_MODEL_DIR` | `cargo bench -p rusty-qr-risk-model` against a real risk model: the folder holding its files. Without it the benchmarks use the tiny test fixture. The `real_model` test (`--features real-model`) also reads it, with the `parity.json` that `ml/quishing/evaluate.py` writes | No |

### Versioning

`version.properties` at the repo root is the single source of truth for the app's `version_name`
(semver) and `build_number` (monotonically increasing Int). Android reads it for
`versionName`/`versionCode`; iOS reads it via env-var expansion in `iosApp/project.yml` for
`MARKETING_VERSION`/`CURRENT_PROJECT_VERSION`. Bump it before each release; on iOS, rerun
`./gradlew generateXcodeProject` after the bump to propagate the new values into the
generated `iosApp.xcodeproj`.

<details>
<summary><b>Rust SDK — standalone commands</b></summary>

<br/>

```bash
cd rustySDK
cargo test --workspace                           # all tests
cargo clippy --workspace --all-targets -- -D warnings  # lint
cargo bench -p rusty-qr-codec                    # benchmarks
cargo deny check                                 # supply chain audit
```

See [`rustySDK/README.md`](rustySDK/README.md) for the full Rust deep dive.

</details>

---

<details>
<summary><b>Architecture</b> — shared commonMain, thin platform bridges, single Rust core</summary>

<br/>

```mermaid
graph TB
    subgraph "commonMain — shared Kotlin (Android + iOS)"
        UI["Compose Multiplatform UI<br/>(screens · components · theme)"]
        MVI["MVI ViewModels<br/>State · Intent · ViewModel"]
        BRIDGE_EXP["expect bridges<br/>(bridge/ package)"]
        QRB["QrBridge<br/>(one object, no actuals)"]
    end

    subgraph "rustyqr-bindings — generated UniFFI Kotlin"
        BIND["Generated bindings<br/>(commonMain API)"]
        BRIDGE_AND["androidMain: JNA → .so"]
        BRIDGE_IOS["nativeMain: cinterop → .a"]
    end

    subgraph "androidMain — Android actuals"
        CAM_AND["CameraPreview → CameraX ImageAnalysis"]
        MISC_AND["Permissions · Haptics · OpenUrl ·<br/>Share · Save · ImageDecoder"]
    end

    subgraph "iosMain — iOS actuals (KMM side)"
        CAM_IOS["CameraPreview → AVFoundation UIKitView"]
        MISC_IOS["Haptics · OpenUrl · Share · Save"]
    end

    subgraph "rustySDK — Rust core + FFI"
        FFI["rusty-qr-ffi<br/>UniFFI proc-macro exports"]
        CORE["rusty-qr-core<br/>QR rules and ports"]
        CODEC["rusty-qr-codec<br/>qrcode · rqrr · image"]
    end

    MVI --> QRB
    QRB --> BIND
    BIND --> BRIDGE_AND
    BIND --> BRIDGE_IOS
    BRIDGE_AND --> FFI
    BRIDGE_IOS --> FFI
    FFI --> CORE
    FFI --> CODEC
    CODEC -->|"implements the ports"| CORE
    MVI --> BRIDGE_EXP
```

All business logic and UI live in `commonMain`. Platform code is minimal — only what the OS
requires (camera hardware, file I/O, haptics, system share sheet, clipboard, URL open).

| Layer     | Technology                          | Responsibility                                              |
|-----------|-------------------------------------|-------------------------------------------------------------|
| UI        | Compose Multiplatform (both)        | Renders state, dispatches intents                           |
| ViewModel | Kotlin (commonMain)                 | Processes intents, owns state, manages the scan gate        |
| Bridge    | `bridge/` package                   | `QrBridge` object over the Rust bindings; expect/actual for platform hardware and OS APIs |
| FFI       | UniFFI (auto-generated Kotlin)      | Marshals types between Kotlin and Rust                      |
| Core      | Rust                                | QR rules: validation, drawing, errors, and the ports        |
| Adapters  | Rust (`rusty-qr-codec`)             | QR symbols (`qrcode`, `rqrr`) and PNG/JPEG (`image`)        |

</details>

<details>
<summary><b>MVI Pattern</b> — State · Intent · ViewModel with strict unidirectional flow</summary>

<br/>

Every screen follows **Model–View–Intent** with strict unidirectional data flow:

```mermaid
graph LR
    USER(("User action"))
    INTENT["Intent<br/>(sealed interface)"]
    VM["ViewModel<br/>onIntent()"]
    STATE["State<br/>(immutable data class)"]
    VIEW["Composable<br/>(pure render)"]

    USER -->|"tap / frame / permission"| INTENT
    INTENT -->|"dispatched to"| VM
    VM -->|"state.update { }"| STATE
    STATE -->|"collectAsState()"| VIEW
    VIEW -->|"emits"| INTENT
```

Rules enforced across every screen:

- **State** is an immutable `data class` — no `var` exposed to composables.
- **Intent** is a `sealed interface` — every user action is an explicit type, not a lambda callback.
- **ViewModel** owns all business logic — composables are pure render functions.
- **Side effects** (haptics, URL open, share, save) are triggered inside `onIntent()`, never inside
  a composable body.
- **Error contract**: ArrowKT `Either<QrError, T>` — never throw for domain errors, never
  `kotlin.Result<T>`.
- **Explicit backing fields** (KEEP-278): `val state: StateFlow<X> field = MutableStateFlow(...)`
  rather than `_state` / `asStateFlow()`.

</details>

<details>
<summary><b>expect/actual Convention</b> — all platform contracts in one <code>bridge/</code> package</summary>

<br/>

All platform-specific contracts and adapters live in a single `bridge/` package — never scattered across feature
packages. The ports they implement (`QrEncoder`, `QrDecoder`, `CameraPermissions`, `ResultActions`, `UrlRiskChecker`)
live in `model/`, in the app's own terms:

```
commonMain/kotlin/com/p2/apps/rustyqr/bridge/
├── QrBridge.kt             // Rust FFI — the QrEncoder and QrDecoder adapter (an object, not an expect)
├── RustUrlRiskChecker.kt   // Rust FFI — the UrlRiskChecker adapter (a class, not an expect)
├── PlatformCameraPermissions.kt // CameraPermissions adapter over the CameraPermission expects (an object)
├── PlatformResultActions.kt // ResultActions adapter: haptic, open, copy (an object)
├── CameraPreview.kt        // camera composable
├── CameraPermission.kt     // runtime permission check + request
├── DebugBuild.kt           // whether this is a debug build
├── FrameFiles.kt           // debug frame recording files
├── HapticFeedback.kt       // tap/success haptic
├── Logging.kt              // platform log line
├── OpenUrl.kt              // open http(s) URL in system browser
├── CopyPlainText.kt        // put plain text on the clipboard
├── ShareQrImage.kt         // system share sheet for PNG bytes
├── SaveQrImage.kt          // save PNG to gallery / Photos
└── ImageDecoder.kt         // PNG bytes → ImageBitmap
```

Every file except the four adapters holds an `expect` with a matching `*.android.kt` and `*.ios.kt` actual.
`QrBridge` is one `commonMain` object over the generated bindings. The `MatchingDeclarationName` detekt rule
is enabled; it accepts the `*.android.kt` / `*.ios.kt` actual naming convention, and actual-only
helper classes are kept `private` so they do not need to match the file name. No lint
suppressions are used.

</details>

<details>
<summary><b>Navigation</b> — two tabs, crossfade, no nav library</summary>

<br/>

No navigation library. Two top-level tabs with `Crossfade`. The scan result is a `ModalBottomSheet`
driven by `ScanViewModel` state, not a navigation destination.

```mermaid
graph LR
    APP["App.kt<br/>Tab state hoisted here"]
    SCAN["ScanScreen<br/>+ ScanResultSheet"]
    GEN["GenerateScreen<br/>+ QrResultCard"]

    APP -->|"Tab.Scan (default)"| SCAN
    APP -->|"Tab.Generate"| GEN
```

Camera lifecycle is gated on both tab visibility and an explicit user action. `CameraPreview` is
composed only when `Tab.Scan` is active **and** the user has tapped Start Scanning. Switching tabs
or dismissing the result sheet returns the screen to idle and unbinds the camera.

</details>

<details>
<summary><b>Theme, Typography, Motion</b> — Material 3 dark, amber primary, MD3 easing</summary>

<br/>

Dark-only Material 3 colour scheme. Feature code accesses colours only through
`MaterialTheme.colorScheme.*` — never direct imports from `Color.kt`.

| Token                 | Value                                    |
|-----------------------|------------------------------------------|
| Primary               | `#F5A623` (amber)                        |
| Background            | `#1A1A1A`                                |
| Surface / Container   | `#1E1E1E` / `#242424`                    |
| Outline               | `#3A3A3A`                                |
| Body font             | Inter                                    |
| Display / mono font   | JetBrains Mono (titles, badges, buttons) |
| Shape scale           | 4 / 8 / 12 / 16 / 28dp (MD3)             |

Motion uses MD3 easing curves from `ui/theme/Motion.kt`:

- `StandardEasing` — tab crossfade, colour animations
- `EmphasizedDecelerate` — elements entering (QR card appear)
- `EmphasizedAccelerate` — elements leaving (input text animates down)

</details>

<details>
<summary><b>Project Structure</b> — module layout across Kotlin, Swift, and Rust</summary>

<br/>

```
Rusty-QR/
├── androidApp/                 # Android app shell: MainActivity, Application, manifest, icons
│
├── composeApp/                 # KMP library — shared UI + Android actuals + iOS actuals
│   ├── src/commonMain/         # Shared Kotlin: UI, ViewModels, bridges (expect)
│   ├── src/androidMain/        # Android actuals + CameraX
│   └── src/iosMain/            # iOS actuals (Kotlin/Native)
│   └── README.md               # shared KMP conventions and bridge layout
│
├── rustyqr-bindings/           # Gradle module: runs Cargo, generates the UniFFI Kotlin bindings
│   └── build/uniffi/bindings/  # generated Kotlin (gitignored)
│
├── iosApp/                     # iOS Xcode project — hosts Compose UI via UIKit
│   ├── project.yml             # XcodeGen source of truth (identity, signing, versioning)
│   ├── iosApp/                 # Swift shell (ContentView wraps mainViewController)
│   └── README.md               # iOS build pipeline + Xcode/XcodeGen details
│
├── rustySDK/                   # Rust workspace — all QR logic
│   ├── crates/core/            # QR rules, ports, types, errors (no FFI, no QR or image library)
│   ├── crates/qr-codec/        # adapters for the QR ports: qrcode, rqrr, image
│   ├── crates/ffi/             # UniFFI thin wrappers
│   ├── crates/wasm/            # wasm-bindgen exports for the browser demo
│   └── README.md               # Rust SDK deep dive (ownership, cargo, FFI types)
│
├── web/rust-demo/              # Browser demo of the wasm crate (index.html + main.js)
├── version.properties          # versionName + buildNumber (single source for Android + iOS)
├── config/detekt/              # Detekt static analysis rules
├── build-logic/                # Convention plugin `rustyqr.kotlin-lint`: shared detekt + ktlint setup for every module
├── .editorconfig               # ktlint style for every Kotlin module
├── docs/                       # PRD, implementation plan, ADRs
└── .husky/                     # Git hooks (pre-commit lint, commit-msg format); `installGitHooks` sets core.hooksPath
```

For per-module details, see the nested READMEs linked above.

</details>

<details>
<summary><b>Tech Stack</b> — versions and libraries at a glance</summary>

<br/>

| Component        | Technology                         | Version       |
|------------------|------------------------------------|---------------|
| Shared UI        | Compose Multiplatform              | 1.12.2        |
| Shared logic     | Kotlin Multiplatform               | 2.4.0         |
| Error handling   | ArrowKT `Either`                   | —             |
| Android camera   | CameraX                            | —             |
| iOS camera       | AVFoundation                       | —             |
| FFI loader       | JNA (Android), via the plugin runtime | —          |
| QR engine        | Rust (edition 2021)                | pinned in `rust-toolchain.toml` |
| QR encoding      | `qrcode` crate                     | 0.14          |
| QR decoding      | `rqrr` crate                       | 0.10          |
| Image processing | `image` crate                      | 0.25          |
| FFI bindings     | UniFFI + Ubique Gradle plugin      | 0.32 / 1.3.4  |
| Rust errors      | `thiserror`                        | 2.x           |
| Kotlin lint      | ktlint + detekt                    | —             |
| Swift lint       | SwiftLint                          | —             |
| Git hooks        | Husky-style (Gradle task)          | —             |
| Xcode project    | XcodeGen                           | —             |
| Dependency audit | `cargo-deny`                       | —             |

</details>

<details>
<summary><b>Code Quality</b> — formatters, linters, hooks, CI</summary>

<br/>

| Check                  | Tool            | Command                                                                        |
|------------------------|-----------------|--------------------------------------------------------------------------------|
| Rust formatting        | `rustfmt`       | `cargo fmt --check`                                                            |
| Rust linting           | Clippy          | `cargo clippy --workspace --all-targets -- -D warnings`                        |
| Rust tests             | Cargo test      | `cargo test --workspace`                                                       |
| Rust benchmarks        | Criterion       | `cargo bench -p rusty-qr-codec`                                                |
| Rust supply chain      | cargo-deny      | `cargo deny check`                                                             |
| Kotlin formatting      | ktlint          | `./gradlew :<module>:ktlintCheck`; `./gradlew lintKotlin` covers every module   |
| Kotlin static analysis | detekt 2.0.0-alpha.6 | `./gradlew :<module>:detekt` (also runs the type-resolved `:composeApp:detektMainAndroid` and `:composeApp:detektHostTestAndroid`, `:androidApp:detektDebug`, `:rustyqr-bindings:detektMainJvm` and `:rustyqr-bindings:detektTestJvm`); `./gradlew lintKotlin` covers every module |
| Font files             | `verifyFontFiles` | `./gradlew :composeApp:verifyFontFiles` (part of `lintKotlin`): every file in `composeResources/font/` must be a real `.ttf`/`.otf` |
| Swift linting          | SwiftLint       | `./gradlew swiftlint`                                                          |
| Pre-commit hook        | Husky           | `lintAll` on staged `.kt`/`.kts`/`.swift`; `verifyFontFiles` on staged font files; `cargo fmt --check` on staged `.rs` |
| Commit messages        | commit-msg hook | Enforces conventional commits (`type(scope): message`)                         |
| iOS CI                 | GitHub Actions  | Rust checks + iOS simulator tests + xcodebuild + `lintAll`                     |

</details>

---

## Third-party fonts

The app bundles two typefaces in `composeApp/src/commonMain/composeResources/font/`. Both are licensed under the
SIL Open Font License 1.1. The licence texts ship inside the app (APK and iOS bundle) from
[`composeResources/files/licenses/`](composeApp/src/commonMain/composeResources/files/licenses), and the source
URLs, versions and file hashes are recorded in [`third_party/fonts/README.md`](third_party/fonts/README.md).

| Font           | Version | Source                                                                       | Licence                                                                                              |
|----------------|---------|------------------------------------------------------------------------------|------------------------------------------------------------------------------------------------------|
| Inter          | 4.1     | [rsms/inter v4.1](https://github.com/rsms/inter/releases/tag/v4.1)           | [`Inter-OFL.txt`](composeApp/src/commonMain/composeResources/files/licenses/Inter-OFL.txt)           |
| JetBrains Mono | 2.242   | [JetBrainsMono v2.242](https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.242) | [`JetBrainsMono-OFL.txt`](composeApp/src/commonMain/composeResources/files/licenses/JetBrainsMono-OFL.txt) |

## Third-party model and libraries (URL risk check)

The URL risk check runs a fine-tuned BERT-mini through Candle. The licence texts ship inside the app from the same
[`composeResources/files/licenses/`](composeApp/src/commonMain/composeResources/files/licenses) folder.

| Component | Used for | Licence |
|---|---|---|
| [BERT-mini](https://huggingface.co/google/bert_uncased_L-4_H-256_A-4) | The base model the risk model is fine-tuned from | [Apache 2.0](composeApp/src/commonMain/composeResources/files/licenses/BERT-mini-Apache-2.0.txt) |
| [pirocheto/phishing-url](https://huggingface.co/datasets/pirocheto/phishing-url) (Hannousse & Yahiouche, 2021) | Training data. Not shipped in the app | [CC BY 4.0, credited](composeApp/src/commonMain/composeResources/files/licenses/PhishingURL-dataset-CC-BY-4.0.txt) |
| [Candle](https://github.com/huggingface/candle) 0.11.1 | Runs the model in the Rust core | [MIT or Apache 2.0, used under Apache 2.0](composeApp/src/commonMain/composeResources/files/licenses/Candle-Apache-2.0.txt) |
| [tokenizers](https://github.com/huggingface/tokenizers) 0.23.2 | Splits a URL into the model's tokens | [Apache 2.0](composeApp/src/commonMain/composeResources/files/licenses/tokenizers-Apache-2.0.txt) |

---

## License

Released under the [MIT License](LICENSE). The bundled fonts and the URL risk check's model and libraries keep their
own licences (see above).
Portfolio project — not published to crates.io, Maven Central, or CocoaPods.
