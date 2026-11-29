//! Generating QR codes through the real adapters: PNG output, sizes and the drawn geometry.
//! Core's own unit tests cover the input rules and the drawing with fake adapters.

mod common;

use common::QR;
use image::{GrayImage, Luma};
use rusty_qr_core::{QrConfig, QrError, QrErrorCorrection};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// PNG file signature — the first 8 bytes of every valid PNG file.
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The largest size the codec accepts.
const MAX_SIZE: u32 = 4096;

fn assert_png(png: &[u8]) {
    assert_eq!(png.get(..8), Some(PNG_MAGIC), "output must start with PNG magic bytes");
}

/// Decodes `png` back to a grayscale image.
fn gray_image(png: &[u8]) -> TestResult<GrayImage> {
    Ok(image::load_from_memory(png)?.to_luma8())
}

#[test]
fn generate_png_produces_a_png_for_text_urls_and_unicode() -> TestResult {
    for content in ["hello", "https://example.com?foo=bar", "Hello 世界 🌍"] {
        let png = QR.generate_png(content, 256)?;
        assert_png(&png);
        assert!(png.len() > 100, "{content:?}: PNG should have meaningful content");
    }
    Ok(())
}

#[test]
fn output_dimensions_match_requested_size() -> TestResult {
    // 256 is not a multiple of the 29 modules of a version 1 code with its quiet zone.
    for size in [256, 300, 512] {
        let image = gray_image(&QR.generate_png("hello", size)?)?;
        assert_eq!((image.width(), image.height()), (size, size), "requested {size}");
    }
    Ok(())
}

#[test]
fn max_size_succeeds() -> TestResult {
    assert_png(&QR.generate_png("hello", MAX_SIZE)?);
    Ok(())
}

#[test]
fn size_without_one_pixel_per_module_is_invalid_input() -> TestResult {
    // "hello" is a 21-module version 1 code: 29 modules with the quiet zone.
    for size in [1, 28] {
        let result = QR.generate_png("hello", size);
        assert!(
            matches!(result, Err(QrError::InvalidInput { .. })),
            "size {size} must be rejected, got {result:?}"
        );
    }
    assert_eq!(gray_image(&QR.generate_png("hello", 29)?)?.width(), 29);

    // A version 40 code is 177 modules, 185 with the quiet zone.
    let big = "a".repeat(2331);
    assert!(matches!(QR.generate_png(&big, 184), Err(QrError::InvalidInput { .. })));
    assert_eq!(gray_image(&QR.generate_png(&big, 185)?)?.width(), 185);
    Ok(())
}

#[test]
fn modules_are_whole_pixels_centred_on_white() -> TestResult {
    // Version 1, 29 modules with the quiet zone: 300 / 29 = 10 px per module, a 290 px drawing, 5 px margin.
    let image = gray_image(&QR.generate_png("hello", 300)?)?;
    let (px, margin) = (10, 5);
    let at = |x: u32, y: u32| image.get_pixel_checked(x, y).map(|&Luma([value])| value);

    // The top row of the top-left finder pattern is 7 dark modules, after 4 light ones of quiet zone, then
    // the separator module.
    let row = margin + 4 * px + px / 2;
    for x in 0..margin + 12 * px {
        let in_finder = (margin + 4 * px..margin + 11 * px).contains(&x);
        let expected = if in_finder { 0 } else { u8::MAX };
        assert_eq!(at(x, row), Some(expected), "pixel ({x}, {row})");
    }
    // Everything outside the drawing is white.
    for edge in [0, margin - 1, margin + 29 * px, 299] {
        for other in [0, 150, 299] {
            assert_eq!(at(edge, other), Some(u8::MAX), "pixel ({edge}, {other})");
            assert_eq!(at(other, edge), Some(u8::MAX), "pixel ({other}, {edge})");
        }
    }
    Ok(())
}

#[test]
fn generate_with_config_produces_a_png_at_every_level() -> TestResult {
    for level in [
        QrErrorCorrection::Low,
        QrErrorCorrection::Medium,
        QrErrorCorrection::Quartile,
        QrErrorCorrection::High,
    ] {
        let png = QR.generate_with_config(
            "hello",
            QrConfig {
                size: 256,
                error_correction: level,
            },
        )?;
        assert_png(&png);
        assert!(png.len() > 100, "level {level:?}: PNG should have meaningful content");
    }
    Ok(())
}
