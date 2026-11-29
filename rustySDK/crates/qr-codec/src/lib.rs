#![forbid(unsafe_code)]
//! The adapters for core's QR ports, and [`qr_codec`], which wires them into a [`QrCodec`].
//!
//! | Port              | Adapter              | Library   |
//! |-------------------|----------------------|-----------|
//! | [`SymbolEncoder`] | [`KanjiFreeEncoder`] | `qrcode`  |
//! | [`SymbolReader`]  | [`GridReader`]       | `rqrr`    |
//! | [`ImageCodec`]    | [`PngJpegCodec`]     | `image`   |
//!
//! Nothing outside this crate imports those libraries. A different library for one port is a new adapter
//! and a change to [`qr_codec`].
//!
//! # Quick start
//!
//! ```rust
//! let codec = rusty_qr_codec::qr_codec();
//!
//! // Encode text into a QR code PNG
//! let png_bytes = codec.generate_png("https://example.com", 256)?;
//!
//! // Decode the PNG back to text
//! let scan = codec.decode(&png_bytes)?;
//! assert_eq!(scan.content, "https://example.com");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`SymbolEncoder`]: rusty_qr_core::SymbolEncoder
//! [`SymbolReader`]: rusty_qr_core::SymbolReader
//! [`ImageCodec`]: rusty_qr_core::ImageCodec

mod encoder;
mod image_codec;
mod reader;
mod segment;

pub use encoder::KanjiFreeEncoder;
pub use image_codec::PngJpegCodec;
pub use reader::GridReader;

use rusty_qr_core::QrCodec;

/// A [`QrCodec`] over this crate's three adapters. Build it once and share it.
pub fn qr_codec() -> QrCodec {
    QrCodec::new(Box::new(KanjiFreeEncoder), Box::new(GridReader), Box::new(PngJpegCodec))
}
