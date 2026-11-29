//! [`PngJpegCodec`]: core's [`ImageCodec`] port over the `image` crate.

use std::io::Cursor;

use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder, ImageReader, Limits};
use rusty_qr_core::{ImageCodec, LumaImage, QrError, MAX_DECODE_DIMENSION};

/// Most bytes the image decoder may allocate for one image (256 MiB), counting the decoded pixel buffer.
///
/// A 48 MP phone photo (8064 x 6048) needs 146 MB as RGB and 195 MB as RGBA, so it still decodes. Without
/// this the `image` default of 512 MiB lets a tiny, highly compressed file claim a 484 MP image, and the
/// grayscale copy and the `rqrr` buffer then triple that.
///
/// This bounds the decoder's own buffer only: a 16384 x 16384 L8 image (256 MiB) passes, and `rqrr` then
/// copies it, for about 512 MiB peak.
const MAX_DECODE_ALLOC_BYTES: u64 = 256 * 1024 * 1024;

/// Writes 8-bit grayscale PNG with `image`'s default settings, and reads PNG or JPEG.
#[derive(Debug, Clone, Copy, Default)]
pub struct PngJpegCodec;

impl ImageCodec for PngJpegCodec {
    fn encode_png(&self, image: &LumaImage) -> Result<Vec<u8>, QrError> {
        let mut buf: Vec<u8> = Vec::new();
        PngEncoder::new(&mut buf)
            .write_image(image.pixels(), image.width(), image.height(), ExtendedColorType::L8)
            .map_err(|e| QrError::ImageError { reason: e.to_string() })?;
        Ok(buf)
    }

    fn decode_luma(&self, bytes: &[u8]) -> Result<LumaImage, QrError> {
        let image_error = |reason: String| QrError::ImageError { reason };
        let mut reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| image_error(e.to_string()))?;
        // `Limits` is non-exhaustive, so it cannot be built with a struct expression.
        let mut limits = Limits::default();
        limits.max_image_width = Some(MAX_DECODE_DIMENSION);
        limits.max_image_height = Some(MAX_DECODE_DIMENSION);
        limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
        reader.limits(limits);
        let luma = reader.decode().map_err(|e| image_error(e.to_string()))?.into_luma8();
        let (width, height) = (luma.width(), luma.height());
        LumaImage::new(width, height, luma.into_raw())
    }
}
