//! The codec every integration test shares, built the way the FFI and wasm crates build theirs.

use std::sync::LazyLock;

use rusty_qr_core::QrCodec;

pub static QR: LazyLock<QrCodec> = LazyLock::new(rusty_qr_codec::qr_codec);
