<div align="center">

# Rusty-QR SDK

### Pure Rust core. Zero panics. Auto-generated Kotlin bindings.

<p>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-edition%202021-CE422B?logo=rust&logoColor=white" />
  <img alt="UniFFI" src="https://img.shields.io/badge/UniFFI-0.32-3B6FE0" />
  <img alt="Tests" src="https://img.shields.io/badge/tests-80%20passing-3DDC84" />
  <img alt="Benchmarks" src="https://img.shields.io/badge/criterion-19%20benches-F5A623" />
  <img alt="Panics" src="https://img.shields.io/badge/panics-0-brightgreen" />
  <img alt="License" src="https://img.shields.io/badge/license-MIT-blue" />
</p>

<p><b>3 crates (core, ffi, wasm) · 80 tests · 0 panics · ~2.2&nbsp;ms to decode a 256 × 256 synthetic frame (Apple Silicon, Criterion)</b></p>

<sub>One codebase, two platforms, zero manual bridging. The SDK exposes six pure functions for QR generation and scanning; UniFFI emits the Kotlin bindings automatically. On-device decode figures are pending.</sub>

<br/><br/>

<a href="../docs/ARCHITECTURE.md"><b>Deep dive: how this Rust crate becomes a .so on Android and a static library on iOS →</b></a>
<br/><sub>Full cross-platform pipeline with sequence diagrams lives in <a href="../docs/ARCHITECTURE.md"><code>docs/ARCHITECTURE.md</code></a></sub>

</div>

---

## Why Rust?

If you're coming from Kotlin or Swift, you might wonder: **why write a mobile library in Rust?**

### The Problem

Mobile teams building cross-platform features face a recurring challenge: writing the same logic
twice (once in Kotlin, once in Swift). This leads to:

- **Logic drift** — subtle differences in how each platform implements the same algorithm
- **Double the bugs** — two codebases means two places for bugs to hide
- **Double the maintenance** — every feature change requires coordinated updates

### Why Not C/C++?

C and C++ are the traditional choice for shared native libraries. But they bring their own problems:

- **Memory unsafety** — buffer overflows, use-after-free, double-free bugs are common and can crash
  your app or create security vulnerabilities
- **Manual memory management** — you must `malloc` and `free` everything yourself, with no compiler
  help
- **Manual bridging** — writing JNI (Java Native Interface) code for Android and C bridging headers
  for iOS is tedious and error-prone

### What Rust Brings

Rust eliminates these problems through its **ownership system** — a set of rules enforced at compile
time that guarantee:

| Guarantee                  | What it means                                                       | Why it matters for mobile                                                  |
|----------------------------|---------------------------------------------------------------------|----------------------------------------------------------------------------|
| **Memory safety**          | No dangling pointers, no buffer overflows, no use-after-free        | Zero memory-related crashes in the shared library                          |
| **No garbage collector**   | Memory is freed deterministically when values go out of scope       | Predictable performance — no GC pauses during QR scanning                  |
| **Thread safety**          | The compiler rejects code with data races at compile time           | Safe to call from any thread (UI thread, camera thread, background thread) |
| **Zero-cost abstractions** | High-level code compiles to the same machine code as hand-written C | Native performance without sacrificing code clarity                        |

### The UniFFI Advantage

Mozilla's [UniFFI](https://mozilla.github.io/uniffi-rs/) tool automatically generates idiomatic
Kotlin bindings from Rust code. Instead of writing JNI boilerplate or C bridging headers
manually, you annotate your Rust functions with `#[uniffi::export]` and UniFFI generates Kotlin data
classes, enum classes, sealed exceptions, and functions. They live in `commonMain` and have one
`actual` per platform, so the same API serves Android (through JNA) and iOS (through Kotlin/Native
cinterop).

The generated code handles all the type marshaling (converting between Rust types and platform
types) automatically.

---

## What Does This SDK Do?

Four stateless, pure functions, plus the URL risk checker. Same input → same output, no side effects, trivially thread-safe.

| Function               | Input                          | Output         | Use Case                                                        |
|------------------------|--------------------------------|----------------|-----------------------------------------------------------------|
| `generate_png`         | text + size                    | PNG bytes      | Generate a QR code image to display in your app                 |
| `decode_qr_from_raw`   | grayscale pixels + dimensions  | decoded text   | Decode from a live camera frame (no image encoding overhead)    |
| `get_library_version`  | —                              | version string | Runtime version check                                           |
| `content_fits`         | text                           | bool           | Whether `generate_png` can encode the text (`false` = too long) |
| `FfiUrlRiskChecker`    | model files by name + threshold, then a URL | `Suspicious { score }` or `NoWarning` | Warn before opening a URL that looks like phishing, on the device |

**Text encoding.** ASCII-only content takes the shortest of the `qrcode` optimiser's per-class
segmentations (numeric, alphanumeric and byte modes mixed) and one whole byte segment, in the smallest
fitting version. Content with any non-ASCII byte is encoded as UTF-8 behind an ECI designator 26 header
(12 bits), in numeric, alphanumeric and byte segments but never Kanji mode. The `qrcode` crate's
automatic parser would pack UTF-8 byte pairs that fall in Shift-JIS ranges into Kanji mode, which
other scanners (iOS Camera, ZXing, Google Lens) decode as Shift-JIS and show garbled, mostly for CJK
text. Text that needs byte mode throughout holds at most 2330 UTF-8 bytes at level M (2952 L, 1662 Q,
1272 H), one byte below the plain byte-mode capacity because of the ECI header; digit and upper-case
runs still pack tighter. ASCII-only content pays no ECI header: the pure-mode limits are unchanged, but mixed
ASCII near the limit can now hold more than before. Decoding returns the original text
for both kinds.

---

## Performance

Measured on Apple Silicon via [Criterion](https://bheisler.github.io/criterion.rs/book/) (100
samples each):

| Operation                      | Time     | Target   | Status   |
|--------------------------------|----------|----------|----------|
| Generate 256px                 | ~1.1 ms  | < 10 ms  | PASS     |
| Generate 1024px                | ~9.9 ms  | < 50 ms  | PASS     |
| Decode PNG 256px               | ~2.3 ms  | < 20 ms  | PASS     |
| Decode PNG 1080px              | ~15.4 ms | < 100 ms | PASS     |
| Decode raw 256px (camera path) | ~2.2 ms  | < 20 ms  | not yet measured on device |
| Full round-trip 256px          | ~3.4 ms  | —        | baseline |

The PNG generate and decode targets are met with significant margin. The camera-path target is not
yet verified: its row is a synthetic 256 × 256 figure, not a device measurement. The inputs are
synthetic images generated by the encoder (256 px, 1024 px and 1080 px squares), not camera frames.
No benchmark covers a 640 × 480 frame, and on-device figures are pending. See
[BENCHMARKS.md](BENCHMARKS.md) for full details.

---

<details>
<summary><b>Project Structure</b> — two layered crates with a strict dependency chain</summary>

<br/>

```
rustySDK/
├── Cargo.toml                 # Workspace definition (lists all crates)
├── Cargo.lock                 # Exact dependency versions (committed to git)
├── deny.toml                  # Supply chain audit config
├── BENCHMARKS.md              # Performance measurements vs targets
│
├── crates/
│   ├── core/                  # The domain: every QR rule, the risk check, and the ports
│   │   ├── Cargo.toml         # Dependencies: thiserror only
│   │   ├── src/
│   │   │   ├── lib.rs         # Public API: re-exports modules
│   │   │   ├── codec.rs       # QrCodec: generate, content_fits, decode, over the three QR ports
│   │   │   ├── encoder.rs     # Validation and drawing (whole pixels per module, quiet zone)
│   │   │   ├── decoder.rs     # Input checks for images and raw frames
│   │   │   ├── symbol.rs      # QrMatrix, and the SymbolEncoder and SymbolReader ports
│   │   │   ├── luma.rs        # LumaImage, LumaFrame, and the ImageCodec port
│   │   │   ├── risk/          # URL risk check: domain types, the model port, RiskChecker
│   │   │   ├── types.rs       # Shared types: QrConfig, ScanResult, QrErrorCorrection
│   │   │   └── error.rs       # QrError enum (5 variants)
│   │   └── tests/risk.rs      # Risk check against fake models
│   │
│   ├── qr-codec/              # The adapters for the QR ports: the only crate that imports qrcode, rqrr, image
│   │   ├── src/
│   │   │   ├── lib.rs         # qr_codec(): a QrCodec over the three adapters
│   │   │   ├── encoder.rs     # KanjiFreeEncoder (qrcode)
│   │   │   ├── segment.rs     # Capacity decision: segmentation and version search
│   │   │   ├── reader.rs      # GridReader (rqrr)
│   │   │   └── image_codec.rs # PngJpegCodec (image)
│   │   ├── tests/             # Integration tests through the real adapters
│   │   │   ├── generation.rs  # PNG output, sizes, drawn geometry
│   │   │   ├── decoding.rs    # Images, raw frames, the image decoder's limits
│   │   │   ├── round_trip.rs  # Encode -> decode preserves content
│   │   │   ├── capacity.rs    # Capacity boundaries per mode and level; content_fits vs generation
│   │   │   ├── determinism.rs # Same input -> identical output
│   │   │   ├── thread_safety.rs # One shared codec used from many threads
│   │   │   └── jpeg_decode.rs # JPEG decode path validation
│   │   └── benches/
│   │       └── qr_benchmarks.rs # Performance benchmarks (Criterion)
│   │
│   └── ffi/                   # THIN wrapper — zero business logic
│       ├── Cargo.toml         # Dependencies: rusty-qr-core, rusty-qr-codec, rusty-qr-risk-model, uniffi, thiserror
│       └── src/
│           └── lib.rs         # UniFFI exports + wrapper types + From/Into conversions
```

The workspace has no binding-generator crate. The Gradle module `:rustyqr-bindings` builds and
runs the generator (see [Generate Bindings](#generate-bindings)).

### Why Several Crates?

Core holds the rules and the ports. Each library sits in an adapter crate that implements a port, and the
FFI crate wires them together:

```mermaid
graph TD
    subgraph "rusty-qr-ffi (library: cdylib + staticlib)"
        FFI[lib.rs<br/>Thin wrappers + UniFFI annotations]
    end

    subgraph "rusty-qr-risk-model (library)"
        RISK[lib.rs<br/>Risk model adapter]
    end

    subgraph "rusty-qr-codec (library)"
        CODEC[lib.rs<br/>QR and image adapters]
    end

    subgraph "rusty-qr-core (library)"
        CORE[lib.rs<br/>Rules and ports]
        RSK[risk/]
        QRC[codec.rs, encoder.rs,<br/>decoder.rs]
        PORTS[symbol.rs, luma.rs]
        TYP[types.rs]
        ERR[error.rs]
    end

    subgraph "External Crates"
        UNIFFI[uniffi]
        QRCODE[qrcode]
        RQRR[rqrr]
        IMG[image]
        CANDLE[candle]
        TOK[tokenizers]
    end

    FFI -->|"path dep: rusty-qr-core"| CORE
    FFI --> UNIFFI
    FFI -->|"path dep: rusty-qr-risk-model"| RISK
    FFI -->|"path dep: rusty-qr-codec"| CODEC
    RISK -->|"implements the risk port"| CORE
    RISK --> CANDLE
    RISK --> TOK
    CODEC -->|"implements the QR ports"| CORE
    CODEC --> QRCODE
    CODEC --> RQRR
    CODEC --> IMG

    CORE --> QRC
    CORE --> PORTS
    CORE --> TYP
    CORE --> ERR
    CORE --> RSK

    style FFI fill:#bbf,stroke:#333
    style CORE fill:#bfb,stroke:#333
```

### How the Crates Talk to Each Other

The two crates form a pipeline — each has a single responsibility and a clear communication path:

**1. `core` (lib.rs) — the engine, knows nothing about FFI**

`core` exposes public modules via `pub mod` and re-exports key types at the crate root. Any Rust
code that lists `rusty-qr-core` as a dependency can call it directly:

```rust
// core/src/lib.rs
pub mod codec;
pub mod luma;
pub mod symbol;
pub mod risk;
pub mod types;
pub mod error;

pub use codec::QrCodec;
pub use luma::{ImageCodec, LumaFrame, LumaImage, MAX_DECODE_DIMENSION};
pub use symbol::{QrMatrix, SymbolEncoder, SymbolReader};
```

`core` depends on `thiserror` alone. It has **zero knowledge of UniFFI, Kotlin, Swift, or any QR,
image or ML library**. Its tests use fake adapters, so you can compile and test it on any platform
(Linux, macOS, Windows, even WASM). `rusty-qr-codec` implements its QR ports with `qrcode`, `rqrr` and
`image`, and `rusty_qr_codec::qr_codec()` returns a ready `QrCodec`.

**2. `ffi` (lib.rs) — the translator, bridges core to mobile platforms**

`ffi/Cargo.toml` declares a **path dependency** on core:

```toml
[dependencies]
rusty-qr-core = { path = "../core" }
rusty-qr-codec = { path = "../qr-codec" }
```

Cargo resolves this at build time within the workspace. The FFI crate is the composition root: it builds
one shared `QrCodec` from the adapters (`static QR: LazyLock<QrCodec> = LazyLock::new(rusty_qr_codec::qr_codec)`). `ffi/src/lib.rs` then does three things:

1. **Mirrors core types** with UniFFI annotations (`FfiScanResult`, `FfiQrError`, etc.)
2. **Implements `From` conversions** from core types to FFI types
3. **Exports thin wrapper functions** — each is a one-liner delegating to core:

```rust
#[uniffi::export]
fn generate_png(content: &str, size: u32) -> Result<Vec<u8>, FfiQrError> {
    QR.generate_png(content, size).map_err(FfiQrError::from)
}
```

The call chain: Kotlin → generated binding → `ffi::generate_png` → `QrCodec::generate_png` → the adapters.
Data flows in as FFI wrapper types, gets converted to core types via `From`/`.into()`, processed by
core, then results are converted back to FFI types for the return trip.

**Binding generation — done by Gradle, not by a crate**

The `ffi` crate compiles to a library with UniFFI metadata baked in by the proc macros. The UniFFI
Gradle plugin (`ch.ubique.uniffi.plugin`, applied in `rustyqr-bindings/build.gradle.kts`) builds
that library and reads the metadata to emit Kotlin source files. No code in this workspace runs
the generator. See [Generate Bindings](#generate-bindings) for the Gradle task.

### The Full Pipeline

```
core (pure Rust logic)
  ↓  path dependency
ffi (adds UniFFI annotations, mirrors types, delegates calls)
  ↓  Gradle runs cargo: librusty_qr_ffi.so (Android) / .a (iOS) / host library
UniFFI Gradle plugin (reads the library metadata → emits Kotlin into rustyqr-bindings/build/uniffi/bindings)
  ↓
Kotlin calls the generated bindings → cross FFI boundary → ffi wrapper → core
```

### Why This Separation?

This is the **Open/Closed Principle** applied at the crate level: `core` is closed for modification
but open for extension. Want to add Python bindings? Add a new crate that depends on `core` — `core`
never changes. If UniFFI releases a breaking change, only `ffi` needs updating. The engine stays
untouched.

</details>

<details>
<summary><b>Key Rust Concepts Used</b> — ownership, <code>Result</code>, enums, traits, feature flags</summary>

<br/>

### Ownership and Borrowing

Rust's most distinctive feature. Every value in Rust has exactly one **owner**. When the owner goes
out of scope, the value is automatically freed — no garbage collector needed.

**Borrowing** lets you temporarily access a value without taking ownership:

```rust
// `content` is borrowed as &str (a reference) — the caller keeps ownership
pub fn generate_png(content: &str, size: u32) -> Result<Vec<u8>, QrError> {
    // content is read here but not consumed
    // When this function returns, the caller still owns the original string
}
```

In the FFI layer, UniFFI converts owned `String` values (from Kotlin) into borrowed `&str`
references for Rust. This avoids unnecessary copies.

### Result and the `?` Operator

Rust has no exceptions. Instead, functions that can fail return `Result<T, E>` — a type that is
either `Ok(value)` or `Err(error)`:

```rust
// This function returns either a Vec<u8> (success) or a QrError (failure)
pub fn generate_png(content: &str, size: u32) -> Result<Vec<u8>, QrError> {
    validate_generate_inputs(content, size)?;  // ? = return early if Err
    let code = encode(content.as_bytes(), GENERATE_PNG_LEVEL.to_ec_level())?;  // ContentTooLong if too long
    render_qr_to_png(&code, size)
}
```

The `?` operator is syntactic sugar: if the expression is `Err`, the function immediately returns
that error. If it's `Ok`, it unwraps the value and continues. This replaces try/catch with
compile-time guarantees that every error is handled.

### Enums with Data (Algebraic Data Types)

Rust enums can carry data in each variant — similar to Kotlin sealed classes or Swift enums with
associated values:

```rust
pub enum QrError {
    InvalidInput { reason: String },     // caller's fault
    EncodingFailed { reason: String },   // the symbol encoder failed, not on capacity
    DecodingFailed { reason: String },   // no QR code found
    ImageError { reason: String },       // PNG/JPEG processing error
    ContentTooLong { reason: String },   // exceeds the largest QR code (declared last)
}
```

UniFFI maps this to:

- **Kotlin**: `sealed class FfiQrException` with subclasses (`InvalidInput`, `EncodingFailed`, `ContentTooLong`, `ImageException`, etc.)

### Traits and Derive Macros

Traits are Rust's equivalent of interfaces. **Derive macros** automatically implement traits:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]  // compiler generates these implementations
#[must_use]                              // warns if the value is ignored
pub struct ScanResult {
    pub content: String,
}
```

| Derive             | What it does                               | Kotlin equivalent      |
|--------------------|--------------------------------------------|------------------------|
| `Debug`            | Enables `{:?}` formatting for logging      | `toString()`           |
| `Clone`            | Enables `.clone()` to create a copy        | `copy()` on data class |
| `PartialEq`        | Enables `==` comparison                    | `equals()`             |
| `thiserror::Error` | Auto-generates `Display` and `Error` impls | —                      |
| `uniffi::Record`   | Makes the type visible across FFI          | —                      |

### Modules and Visibility

Rust organises code into **modules**. By default, everything is private. You explicitly mark items
as `pub` (public):

```rust
// lib.rs — the crate root, defines what's publicly accessible
pub mod encoder;   // makes the encoder module public
pub mod decoder;
pub mod error;
pub mod types;

pub use error::QrError;  // re-exports QrError at the crate root
```

This gives precise control over what consumers can access — the public API is a deliberate, curated
surface.

### Feature Flags

Dependencies can be pulled in with only the features you need, reducing binary size:

```toml
# Instead of pulling in ALL of the image crate (formats, filters, etc.)...
image = "0.25"

# ...we pull in only PNG and JPEG support:
image = { version = "0.25", default-features = false, features = ["png", "jpeg"] }
```

This is critical for mobile — every kilobyte matters in your APK/IPA.

</details>

<details>
<summary><b>Understanding Cargo</b> — Rust's build tool, workspaces, and crate types</summary>

<br/>

**Cargo** is Rust's build tool and package manager — think Gradle (Android) or SPM (iOS), but for
Rust.

### Key Files

| File         | Purpose                                       | Analogy                                |
|--------------|-----------------------------------------------|----------------------------------------|
| `Cargo.toml` | Project configuration, dependencies, metadata | `build.gradle.kts` / `Package.swift`   |
| `Cargo.lock` | Exact resolved dependency versions            | `gradle.lockfile` / `Package.resolved` |
| `deny.toml`  | Supply chain security policy                  | `dependencyCheck` plugin config        |

### Workspaces

A **workspace** is a collection of related crates (packages) that share a single `Cargo.lock` and
build output directory. Our workspace members:

```toml
# rustySDK/Cargo.toml
[workspace]
members = ["crates/core", "crates/ffi", "crates/qr-codec", "crates/risk-model", "crates/wasm", "patches/paste"]
resolver = "2"
```

This is similar to a Gradle multi-module project. Each crate has its own `Cargo.toml` defining its
dependencies.

### Crate Types

The FFI crate builds as two different library types:

```toml
[lib]
crate-type = ["cdylib", "staticlib"]
```

| Type        | Output                                    | Used by                                            |
|-------------|-------------------------------------------|----------------------------------------------------|
| `cdylib`    | `.so` (Linux/Android) or `.dylib` (macOS) | Android loads this via JNA at runtime              |
| `staticlib` | `.a` (static archive)                     | iOS links this into the app binary at compile time |

</details>

<details>
<summary><b>How the Code Flows</b> — sequence diagrams for generate, decode, and camera paths</summary>

<br/>

### QR Generation

```mermaid
sequenceDiagram
    participant App as Mobile App
    participant FFI as FFI Layer (ffi/lib.rs)
    participant Enc as QrCodec (core)
    participant QR as SymbolEncoder (qrcode)
    participant Img as ImageCodec (image)
    App ->> FFI: generate_png("Hello", 256)
    FFI ->> Enc: generate_png("Hello", 256)
    Enc ->> Enc: validate_generate_inputs()
    Note over Enc: Empty content? Size out of range?<br/>Fail fast before expensive work
    Enc ->> QR: encode(bytes, level M)
    QR -->> Enc: QrMatrix
    Enc ->> Enc: draw on a white 256x256 canvas<br/>(whole pixels per module, centred)
    Enc ->> Img: encode_png(LumaImage)
    Img -->> Enc: PNG bytes (Vec u8)
    Enc -->> FFI: Ok(png_bytes)
    FFI -->> App: PNG bytes (ByteArray)
```

### QR Decoding (Saved Image, Web Demo)

```mermaid
sequenceDiagram
    participant App as Web demo
    participant FFI as wasm layer
    participant Dec as QrCodec (core)
    participant Img as ImageCodec (image)
    participant RQ as SymbolReader (rqrr)
    App ->> FFI: decodeImage(jpeg_bytes)
    FFI ->> Dec: decode(&jpeg_bytes)
    Dec ->> Dec: Validate non-empty
    Dec ->> Img: decode_luma(bytes), with size limits
    Img -->> Dec: LumaImage
    Dec ->> RQ: read(frame)
    Note over RQ: detect grids, decode the first
    RQ -->> Dec: decoded text
    Dec -->> FFI: Ok(ScanResult { content })
    FFI -->> App: decoded text
```

### QR Decoding (Live Camera Frame)

This is the **performance-critical path** — called on every camera frame during live scanning:

```mermaid
sequenceDiagram
    participant Cam as Camera (CameraX / AVFoundation)
    participant App as Mobile App
    participant FFI as FFI Layer
    participant Dec as QrCodec (core)
    participant RQ as SymbolReader (rqrr)
    Cam ->> App: Y-plane (grayscale bytes)
    Note over Cam, App: Android: ImageProxy.planes[0]<br/>iOS: CVPixelBuffer Y-plane
    App ->> FFI: decode_qr_from_raw(pixels, 640, 480)
    FFI ->> Dec: decode_from_raw(&pixels, 640, 480)
    Dec ->> Dec: LumaFrame::new checks dimensions, buffer size
    Dec ->> RQ: read(frame), borrowing the pixels
    Note over Dec, RQ: No image decoding and no copy —<br/>raw pixels go directly to QR scanner
    RQ -->> Dec: decoded text (or error)
    Dec -->> FFI: Ok(FfiScanResult) or Err(FfiQrError)
    FFI -->> App: Result
```

The key optimisation: `decode_qr_from_raw` skips the image decode step entirely. Camera APIs provide
raw grayscale pixels, and the reader takes them as a borrowed `LumaFrame` — no PNG/JPEG
encoding/decoding and no copy in between.

### End-to-End Architecture

```mermaid
graph TB
    subgraph "Mobile App (Android / iOS)"
        UI[UI Layer<br/>Compose Multiplatform]
        VM[ViewModel<br/>MVI Pattern]
        Bridge[QrBridge<br/>commonMain object]
    end

    subgraph "FFI Boundary (auto-generated by UniFFI)"
        KT[Kotlin Bindings<br/>com.p2.apps.rustyqr.rust]
    end

    subgraph "Rust SDK"
        FFI[ffi crate<br/>Thin wrappers, composition root]
        Core[core crate<br/>Rules and ports]
        Codec[qr-codec crate<br/>qrcode, rqrr, image]
    end

    UI --> VM
    VM --> Bridge
    Bridge --> KT
    KT --> FFI
    FFI --> Core
    FFI --> Codec
    Codec -->|"implements the ports"| Core
```

</details>

<details>
<summary><b>The FFI Boundary</b> — how Rust types cross into Kotlin</summary>

<br/>

The FFI (Foreign Function Interface) layer is the bridge between Rust and mobile platforms. Here's
how types cross the boundary:

### Type Mapping

The Kotlin types are the ones in `rustyqr-bindings/build/uniffi/bindings/commonMain`.

| Rust (core)         | Rust (ffi wrapper)     | Kotlin (generated)                  |
|---------------------|------------------------|-------------------------------------|
| `ScanResult`        | `FfiScanResult`        | `FfiScanResult` (data class)        |
| `QrError`           | `FfiQrError`           | `FfiQrException` (sealed class)     |
| `Vec<u8>` / `&[u8]` | `Vec<u8>` / `&[u8]`    | `ByteArray`                         |
| `String` / `&str`   | `String` / `&str`      | `String`                            |
| `u32`               | `u32`                  | `UInt`                              |

### Why Wrapper Types?

The core crate has no UniFFI dependency — this is a deliberate design choice. So the FFI crate
defines its own wrapper types that mirror the core types but add UniFFI derives:

```rust
// Core type (no UniFFI dependency)
#[derive(Debug, Clone)]
pub struct ScanResult { pub content: String }

// FFI wrapper (adds UniFFI derive)
#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiScanResult { pub content: String }

// Conversion between them
impl From<rusty_qr_core::ScanResult> for FfiScanResult { ... }
```

### Class Relationship Diagram

```mermaid
classDiagram
    direction LR

    namespace core {
        class QrErrorCorrection {
            <<enum>>
            Low
            Medium
            Quartile
            High
            +to_ec_level() EcLevel
        }

        class QrConfig {
            <<struct>>
            +size u32
            +error_correction QrErrorCorrection
        }

        class ScanResult {
            <<struct>>
            +content String
        }

        class QrError {
            <<enum>>
            InvalidInput~reason String~
            EncodingFailed~reason String~
            DecodingFailed~reason String~
            ImageError~reason String~
            ContentTooLong~reason String~
        }
    }

    namespace ffi {
        class FfiScanResult {
            <<uniffi Record>>
            +content String
        }

        class FfiQrError {
            <<uniffi Error>>
            InvalidInput~reason String~
            EncodingFailed~reason String~
            DecodingFailed~reason String~
            ImageError~reason String~
            ContentTooLong~reason String~
        }
    }

    QrConfig *-- QrErrorCorrection : contains

    QrError ..> FfiQrError : From into ffi
    ScanResult ..> FfiScanResult : From into ffi
```

Every export takes plain values in (`&str`, `&[u8]`, `u32`), so the `From` conversions only run
**from core → FFI**, for outputs: scan results and errors. `QrConfig` stays a core type, used inside core.

### One-Liner Delegation

Every FFI function is a single line that calls into core, through the shared `QrCodec`:

```rust
#[uniffi::export]
fn generate_png(content: &str, size: u32) -> Result<Vec<u8>, FfiQrError> {
    QR.generate_png(content, size).map_err(FfiQrError::from)
}
```

This rule is enforced by convention: **if you're writing an `if` statement in the FFI crate, it
belongs in core.**

</details>

<details>
<summary><b>Error Handling</b> — zero panics, five typed variants, upfront validation</summary>

<br/>

### No Exceptions, No Panics

Rust has no exceptions. Instead, every function that can fail returns `Result<T, QrError>`:

```mermaid
graph LR
    A[Function Call] --> B{Result}
    B -->|Ok| C[Success Value]
    B -->|Err| D[QrError variant]
    D --> E[InvalidInput]
    D --> F[EncodingFailed]
    D --> G[DecodingFailed]
    D --> H[ImageError]
    D --> I[ContentTooLong]
```

The library guarantees **zero panics** in production code. A panic in Rust is equivalent to an
unhandled exception — it would crash the mobile app. Every error is caught and returned as a typed
`QrError` variant.

### Error Variants

| Variant          | When it occurs                                          | Caller action                              |
|------------------|---------------------------------------------------------|--------------------------------------------|
| `InvalidInput`   | Empty content, size = 0, size > 4096, size too small for one pixel per module (29 to 185 px), empty image bytes | Fix the input — never retry                |
| `EncodingFailed` | The symbol encoder failed; not expected for text input   | Report as a bug                            |
| `DecodingFailed` | No QR code found in image                               | Expected — not all images contain QR codes |
| `ImageError`     | PNG/JPEG parsing failed, image encoding error, or the image to decode is over the decoder limits (16384 px per side, 256 MiB to decode; a 108 MP photo or a very wide panorama is refused) | Check the image format                     |
| `ContentTooLong` | Content exceeds the largest QR code at the chosen level | Shorten the text or lower the EC level; `content_fits` reports whether it fits |

### Validation Pattern

All input validation happens **upfront**, before any expensive work:

```rust
fn validate_generate_inputs(content: &str, size: u32) -> Result<(), QrError> {
    if content.is_empty() {
        return Err(QrError::InvalidInput {
            reason: "content must not be empty".into(),
        });
    }
    if size == 0 || size > MAX_SIZE {
        return Err(QrError::InvalidInput {
            reason: format!("size must be 1..={MAX_SIZE}, got {size}"),
        });
    }
    Ok(())
}
```

</details>

<details>
<summary><b>Testing</b> — 102 tests across core, the adapters and the FFI, 7 browser tests, plus benches</summary>

<br/>

### Test Tiers

| Tier              | Location                | Count | What it validates                              |
|-------------------|-------------------------|-------|------------------------------------------------|
| Core unit tests   | `crates/core/src/`      | 17    | Input rules, drawing and the ports' domain types, against fake adapters |
| Core integration  | `crates/core/tests/`    | 12    | The risk check against fake models             |
| Adapter unit tests | `crates/qr-codec/src/` | 12    | Segmentation and capacity, every version round trip |
| Adapter integration | `crates/qr-codec/tests/` | 35 | Through the real libraries: generation 6, decoding 8, capacity 10, round trip 5, determinism 2, thread safety 3, JPEG 1 |
| Risk model tests  | `crates/risk-model/tests/` | 9  | The BERT adapter against a NumPy reference     |
| FFI tests         | `crates/ffi/src/lib.rs` | 15    | Type conversion, delegation, error propagation |
| Doctests          | `crates/core`, `crates/qr-codec` | 2 | Examples in the documentation compile and run |
| Browser tests (`wasm-pack`) | `crates/wasm/tests/` | 7 | The wasm exports in headless Chrome; `cargo test` does not count or run these |
| Benchmarks        | `crates/core/benches/`  | 19    | Performance against PRD targets (not tests; run with `cargo bench`) |

The counts are from `cd rustySDK && cargo test --workspace` (40 + 10 + 2 + 1 + 6 + 3 + 16 + 2 = 80); the 5 browser tests run with `wasm-pack test --headless --chrome crates/wasm`.

### What's Tested

```mermaid
mindmap
  root((Test Coverage))
    Encoder
      Valid PNG output
      All 4 EC levels
      Size boundaries 1-4096
      Empty content rejection
      QR capacity overflow
      Unicode content
      Deterministic output
    Decoder
      PNG decode
      JPEG decode
      Raw pixel decode
      Empty input rejection
      Invalid image rejection
      No-QR-found error
      Buffer size mismatch
    Round-Trip
      ASCII content preserved
      Unicode preserved
      Long content 2000+ chars
      All EC levels
      Command dispatcher
    Cross-Cutting
      Thread safety 8 threads
      Determinism
      FFI type conversion
      FFI error propagation
      FFI delegation matches core
```

</details>

<details>
<summary><b>Commands Reference</b> — build, test, lint, bench, bindings, audit</summary>

<br/>

### Prerequisites

```bash
# Install Rust (if not already installed)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install cargo-deny for supply chain auditing
cargo install cargo-deny
```

### Build

```bash
# Check that the code compiles (fast, doesn't produce binaries)
cargo check --workspace

# Build all crates (debug mode)
cargo build --workspace

# Build the FFI crate only (produces .dylib/.so and .a)
cargo build -p rusty-qr-ffi

# Build in release mode (optimised, smaller binary)
cargo build -p rusty-qr-ffi --release
```

### Test

```bash
# Run all tests across all crates
cargo test --workspace

# Run tests for a specific crate
cargo test -p rusty-qr-core
cargo test -p rusty-qr-codec
cargo test -p rusty-qr-ffi

# Run a specific test by name
cargo test round_trip_preserves_content

# Run tests with output visible (normally suppressed on success)
cargo test --workspace -- --nocapture
```

### Lint

```bash
# Check formatting (does not modify files)
cargo fmt --check

# Auto-fix formatting
cargo fmt

# Run Clippy (Rust's linter) — all warnings treated as errors
cargo clippy --workspace --all-targets -- -D warnings
```

### Benchmark

```bash
# Run all benchmarks (takes ~2 minutes)
cargo bench -p rusty-qr-codec

# Run a specific benchmark
cargo bench -p rusty-qr-codec -- generate_png_256px

# Quick benchmark run (fewer samples, faster)
cargo bench -p rusty-qr-codec -- --quick
```

Benchmark results are saved to `target/criterion/` with HTML reports you can open in a browser.

### Generate Bindings

Gradle generates the bindings; run it from the repository root, not from `rustySDK/`:

```bash
./gradlew :rustyqr-bindings:buildBindings
```

The task installs the UniFFI bindgen, builds the host library with Cargo and writes the Kotlin bindings to
`rustyqr-bindings/build/uniffi/bindings/` (`commonMain`, `androidMain`, `nativeMain`, `jvmMain`).
Any app build runs it automatically. The first run also compiles the UniFFI Kotlin generator with
`cargo install`, which takes several minutes.

### Security Audit

```bash
# Run supply chain checks (licenses, advisories, duplicate crates)
cargo deny check
```

### Full CI Check (run all of these before committing)

```bash
cargo fmt --check && \
cargo clippy --workspace --all-targets -- -D warnings && \
cargo test --workspace && \
cargo deny check
```

`cargo deny check` is expected to pass with no advisory ignores; any failure is a real one.

</details>

<details>
<summary><b>Supply Chain Security</b> — <code>cargo-deny</code> policy</summary>

<br/>

The project uses [`cargo-deny`](https://embarkstudios.github.io/cargo-deny/) to audit dependencies.
The configuration in `deny.toml` enforces:

| Check          | Policy                                                                               |
|----------------|--------------------------------------------------------------------------------------|
| **Advisories** | All dependencies checked against [RustSec Advisory Database](https://rustsec.org/)   |
| **Licenses**   | Only permissive licenses allowed (MIT, Apache-2.0, MPL-2.0, BSD, ISC, Zlib, Unicode) |
| **Sources**    | Only crates.io allowed — no unknown registries or git dependencies                   |
| **Bans**       | Duplicate crate versions produce warnings                                            |

</details>

<details>
<summary><b>Glossary</b> — Cargo, crates, ownership, traits, FFI terms</summary>

<br/>

| Term                | Definition                                                                                       |
|---------------------|--------------------------------------------------------------------------------------------------|
| **Cargo**           | Rust's build tool and package manager (like Gradle or SPM)                                       |
| **Crate**           | A Rust package — either a library or a binary (like a Gradle module)                             |
| **Workspace**       | A collection of related crates sharing a build directory and lockfile                            |
| **`Cargo.toml`**    | A crate's manifest file — declares name, version, and dependencies                               |
| **`Cargo.lock`**    | Records exact resolved dependency versions (committed to git for libraries)                      |
| **Ownership**       | Rust's memory model — every value has exactly one owner; freed when owner goes out of scope      |
| **Borrowing (`&`)** | Temporary read access to a value without taking ownership                                        |
| **`Result<T, E>`**  | A type that is either `Ok(T)` (success) or `Err(E)` (failure) — Rust's alternative to exceptions |
| **`?` operator**    | Syntactic sugar: return early if `Err`, unwrap if `Ok`                                           |
| **`Vec<u8>`**       | A growable byte array (like `ByteArray` in Kotlin or `Data` in Swift)                            |
| **`&str`**          | A borrowed string slice — a reference to string data without owning it                           |
| **`String`**        | An owned, heap-allocated string (like `String` in Kotlin/Swift)                                  |
| **Trait**           | An interface that types can implement (like Kotlin `interface` or Swift `protocol`)              |
| **Derive macro**    | Auto-generates trait implementations at compile time (`#[derive(Debug, Clone)]`)                 |
| **`#[must_use]`**   | Compiler warning if a return value is ignored                                                    |
| **`thiserror`**     | A library for deriving `Error` trait implementations with custom messages                        |
| **UniFFI**          | Mozilla's tool for generating foreign-language bindings (here: Kotlin) from Rust code            |
| **`cdylib`**        | A C-compatible dynamic library (`.so` on Android, `.dylib` on macOS)                             |
| **`staticlib`**     | A static library (`.a`) linked into the binary at compile time (used by iOS)                     |
| **Clippy**          | Rust's official linter — catches common mistakes and suggests improvements                       |
| **Criterion**       | The standard Rust benchmarking framework (statistical, runs on stable Rust)                      |
| **`cargo-deny`**    | Supply chain auditing tool (licenses, security advisories, dependency hygiene)                   |
| **FFI**             | Foreign Function Interface — the mechanism for calling Rust from other languages                 |
| **Proc macro**      | A compile-time code generator (UniFFI uses these: `#[uniffi::export]`)                           |
| **Feature flag**    | Conditional compilation — pull in only the parts of a dependency you need                        |

</details>
