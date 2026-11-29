//! Determinism tests: same input must always produce the same output.
//!
//! PRD 5.2 requires that identical inputs yield byte-identical outputs.

mod common;

use common::QR;
use rusty_qr_core::{QrConfig, QrErrorCorrection};

#[test]
fn generate_is_deterministic() -> Result<(), Box<dyn std::error::Error>> {
    let a = QR.generate_png("test", 256)?;
    let b = QR.generate_png("test", 256)?;
    assert_eq!(a, b, "generate_png must be deterministic for identical inputs");
    Ok(())
}

#[test]
fn generate_with_config_is_deterministic() -> Result<(), Box<dyn std::error::Error>> {
    let config_a = QrConfig {
        size: 512,
        error_correction: QrErrorCorrection::Quartile,
    };
    let config_b = QrConfig {
        size: 512,
        error_correction: QrErrorCorrection::Quartile,
    };
    let a = QR.generate_with_config("determinism check", config_a)?;
    let b = QR.generate_with_config("determinism check", config_b)?;
    assert_eq!(a, b, "generate_with_config must be deterministic for identical inputs");
    Ok(())
}
