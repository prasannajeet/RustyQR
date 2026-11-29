//! Reading QR codes through the real adapters: images, camera frames, and the image decoder's limits.
//! Core's own unit tests cover the input rules with fake adapters.

mod common;

use common::QR;
use rusty_qr_core::{QrConfig, QrError, QrErrorCorrection, MAX_DECODE_DIMENSION};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn decode_valid_qr_png() -> TestResult {
    let png = QR.generate_png("test", 256)?;
    assert_eq!(QR.decode(&png)?.content, "test");
    Ok(())
}

#[test]
fn decode_invalid_image_data_fails() {
    let result = QR.decode(&[0xFF, 0x00, 0x42]);
    assert!(matches!(result, Err(QrError::ImageError { .. })), "got {result:?}");
}

#[test]
fn decode_image_without_qr_fails() -> TestResult {
    use image::codecs::png::PngEncoder;
    use image::{ExtendedColorType, ImageEncoder};

    let white_pixels = vec![255u8; 16 * 16];
    let mut buf: Vec<u8> = Vec::new();
    PngEncoder::new(&mut buf).write_image(&white_pixels, 16, 16, ExtendedColorType::L8)?;

    let result = QR.decode(&buf);
    assert!(matches!(result, Err(QrError::DecodingFailed { .. })), "got {result:?}");
    Ok(())
}

#[test]
fn decode_from_raw_valid() -> TestResult {
    let png = QR.generate_png("hello raw", 256)?;
    let luma = image::load_from_memory(&png)?.to_luma8();
    let (w, h) = (luma.width(), luma.height());
    assert_eq!(QR.decode_from_raw(luma.as_raw(), w, h)?.content, "hello raw");
    Ok(())
}

#[test]
fn a_blank_frame_has_no_code() {
    let result = QR.decode_from_raw(&[255; 64 * 64], 64, 64);
    assert!(matches!(result, Err(QrError::DecodingFailed { .. })), "got {result:?}");
}

#[test]
fn decode_with_config_high_ec() -> TestResult {
    let config = QrConfig {
        size: 512,
        error_correction: QrErrorCorrection::High,
    };
    let png = QR.generate_with_config("hi", config)?;
    assert_eq!(QR.decode(&png)?.content, "hi");
    Ok(())
}

/// CRC-32 (IEEE) as PNG chunks use it.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn png_chunk(kind: [u8; 4], data: &[u8]) -> Vec<u8> {
    let mut chunk = Vec::new();
    chunk.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    chunk.extend_from_slice(&body);
    chunk.extend_from_slice(&crc32(&body).to_be_bytes());
    chunk
}

/// A few dozen bytes that declare a `width` x `height` 8-bit RGB PNG whose pixels are never stored.
fn png_declaring(width: u32, height: u32) -> Vec<u8> {
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend(png_chunk(*b"IHDR", &header));
    // An empty stored zlib stream, so the header parses to the point where limits are checked.
    png.extend(png_chunk(*b"IDAT", &[0x78, 0x01, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01]));
    png.extend(png_chunk(*b"IEND", &[]));
    png
}

#[test]
fn decode_rejects_images_over_the_limits_without_allocating_them() {
    // 30000 x 30000 and 16385 x 1 break the dimension limit. 11000 x 11000 RGB (363 MB) is under the
    // dimension limit and under the `image` default of 512 MiB, so only the codec's allocation limit rejects it.
    for (width, height) in [(30_000, 30_000), (11_000, 11_000), (MAX_DECODE_DIMENSION + 1, 1)] {
        let png = png_declaring(width, height);
        assert!(png.len() < 200);
        let result = QR.decode(&png);
        assert!(
            matches!(&result, Err(QrError::ImageError { reason }) if reason.to_lowercase().contains("limit")),
            "{width}x{height}: got {result:?}"
        );
    }
}

#[test]
fn decode_accepts_a_photo_sized_image() -> TestResult {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::{imageops, DynamicImage, GrayImage, ImageEncoder, Luma};

    // 8064 x 6048 (48 MP) RGB with a QR code in the middle.
    let code = image::load_from_memory(&QR.generate_png("photo", 1024)?)?.to_luma8();
    let mut photo = GrayImage::from_pixel(8064, 6048, Luma([255]));
    imageops::replace(&mut photo, &code, 3520, 2512);
    let rgb = DynamicImage::ImageLuma8(photo).to_rgb8();
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::NoFilter).write_image(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        image::ExtendedColorType::Rgb8,
    )?;
    drop(rgb);
    assert_eq!(QR.decode(&png)?.content, "photo");
    Ok(())
}
