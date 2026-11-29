//! JPEG decode test: validates the JPEG decode path of `QrCodec::decode`.
//!
//! Generates a QR code as PNG, re-encodes the pixels as JPEG, and then
//! decodes the JPEG bytes to confirm the content survives the lossy format.

mod common;

use common::QR;

#[test]
fn decode_jpeg_encoded_qr() -> Result<(), Box<dyn std::error::Error>> {
    // Generate a QR PNG at a large size so the QR code survives JPEG compression.
    let png = QR.generate_png("jpeg test", 1024)?;

    // Load the PNG and re-encode as JPEG.
    let img = image::load_from_memory(&png)?;
    let mut jpeg_buf: Vec<u8> = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut jpeg_buf);
    img.write_to(&mut cursor, image::ImageFormat::Jpeg)?;

    // Decode the JPEG bytes through the public API.
    let result = QR.decode(&jpeg_buf)?;
    assert_eq!(result.content, "jpeg test", "JPEG decode must preserve QR content");
    Ok(())
}
