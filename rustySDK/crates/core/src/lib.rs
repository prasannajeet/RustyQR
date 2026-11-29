#![forbid(unsafe_code)]
//! `rusty-qr-core` — the domain of `RustyQR`: QR code generation and scanning rules, and the URL risk check.
//!
//! Core owns the rules and the ports. It depends on no QR, image or ML library: each one is an adapter in
//! its own crate that implements a port here, and the FFI and wasm crates wire them together. Core has
//! **no `UniFFI` dependency** either; the `rusty-qr-ffi` crate adds the derives.
//!
//! # Crate layout
//!
//! | Module     | Purpose |
//! |------------|---------|
//! | [`codec`]  | [`QrCodec`]: generation and scanning over the three QR ports |
//! | [`symbol`] | [`QrMatrix`] and the [`SymbolEncoder`] and [`SymbolReader`] ports |
//! | [`luma`]   | [`LumaImage`], [`LumaFrame`] and the [`ImageCodec`] port |
//! | [`types`]  | Shared value types (`QrConfig`, `QrErrorCorrection`, `ScanResult`) |
//! | [`error`]  | `QrError` enum used by all fallible QR operations |
//! | [`risk`]   | URL risk check: domain types, the model port and `assess` |
//!
//! The adapters for the QR ports are in `rusty-qr-codec`, whose `qr_codec()` builds a ready [`QrCodec`].

pub mod codec;
mod decoder;
mod encoder;
pub mod error;
pub mod luma;
pub mod risk;
pub mod symbol;
pub mod types;

pub use codec::QrCodec;
pub use error::QrError;
pub use luma::{ImageCodec, LumaFrame, LumaImage, MAX_DECODE_DIMENSION};
pub use symbol::{QrMatrix, SymbolEncoder, SymbolReader};
pub use types::{QrConfig, QrErrorCorrection, ScanResult};

/// Returns the version of this library as declared in `Cargo.toml`. Never empty.
#[must_use]
pub fn library_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn library_version_matches_cargo() {
        assert_eq!(super::library_version(), "0.1.0");
    }
}
