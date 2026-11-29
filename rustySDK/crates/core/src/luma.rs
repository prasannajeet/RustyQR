//! Grayscale images, and the port that turns them into image files and back.
//!
//! Core draws QR codes as a [`LumaImage`] and reads them from a [`LumaFrame`]. The [`ImageCodec`] port
//! is the only place an image file format appears; its adapter lives outside core.

use crate::QrError;

/// Longest side of an image file that [`ImageCodec::decode_luma`] accepts, in pixels.
///
/// An adapter must reject a larger image from its header, before it allocates any pixel.
pub const MAX_DECODE_DIMENSION: u32 = 16_384;

/// Checks that `len` bytes hold a `width` × `height` grayscale image.
fn check_len(len: usize, width: u32, height: u32) -> Result<(), QrError> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| QrError::InvalidInput {
            reason: "width * height overflows usize".into(),
        })?;
    if len != expected {
        return Err(QrError::InvalidInput {
            reason: format!("pixels.len() ({len}) must equal width * height ({expected})"),
        });
    }
    Ok(())
}

/// A grayscale image that owns its pixels: one byte per pixel, 0 black to 255 white, row by row with
/// no padding.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct LumaImage {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl LumaImage {
    /// An image of `width` × `height` pixels.
    ///
    /// # Errors
    ///
    /// [`QrError::InvalidInput`] if `pixels.len()` is not `width * height`, or that product overflows.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, QrError> {
        check_len(pixels.len(), width, height)?;
        Ok(Self { width, height, pixels })
    }

    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixels, row by row.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The image as a borrowed frame, for a [`crate::SymbolReader`].
    pub fn frame(&self) -> LumaFrame<'_> {
        LumaFrame {
            width: self.width,
            height: self.height,
            pixels: &self.pixels,
        }
    }
}

/// A borrowed grayscale frame, such as a camera's Y plane. Same layout as [`LumaImage`].
///
/// Borrowing lets a camera frame reach the reader without a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LumaFrame<'a> {
    width: u32,
    height: u32,
    pixels: &'a [u8],
}

impl<'a> LumaFrame<'a> {
    /// A frame of `width` × `height` pixels over `pixels`.
    ///
    /// # Errors
    ///
    /// [`QrError::InvalidInput`] if `pixels` is empty, `width` or `height` is zero, or `pixels.len()` is not
    /// `width * height`.
    pub fn new(pixels: &'a [u8], width: u32, height: u32) -> Result<Self, QrError> {
        if pixels.is_empty() {
            return Err(QrError::InvalidInput {
                reason: "pixels must not be empty".into(),
            });
        }
        if width == 0 || height == 0 {
            return Err(QrError::InvalidInput {
                reason: "width and height must be greater than 0".into(),
            });
        }
        check_len(pixels.len(), width, height)?;
        Ok(Self { width, height, pixels })
    }

    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixels, row by row: exactly `width * height` bytes.
    #[must_use]
    pub fn pixels(&self) -> &'a [u8] {
        self.pixels
    }
}

/// Turns a [`LumaImage`] into an image file, and an image file into a [`LumaImage`].
///
/// The port for the image codec. Implementations must be deterministic: the same image always gives the
/// same bytes.
pub trait ImageCodec {
    /// Encodes `image` as an 8-bit grayscale PNG.
    ///
    /// # Errors
    ///
    /// [`QrError::ImageError`] if the image cannot be written.
    fn encode_png(&self, image: &LumaImage) -> Result<Vec<u8>, QrError>;

    /// Decodes PNG or JPEG `bytes` to grayscale.
    ///
    /// # Errors
    ///
    /// [`QrError::ImageError`] if the bytes are not an image it can read, or the image is over
    /// [`MAX_DECODE_DIMENSION`] on a side or needs more memory than the adapter allows. Both limits are
    /// checked before the pixels are allocated.
    fn decode_luma(&self, bytes: &[u8]) -> Result<LumaImage, QrError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invalid_reason<T: std::fmt::Debug>(result: Result<T, QrError>) -> String {
        match result {
            Err(QrError::InvalidInput { reason }) => reason,
            other => format!("not InvalidInput: {other:?}"),
        }
    }

    #[test]
    fn a_frame_reports_each_invalid_input_reason() {
        assert_eq!(invalid_reason(LumaFrame::new(&[], 0, 0)), "pixels must not be empty");
        assert_eq!(
            invalid_reason(LumaFrame::new(&[0; 4], 0, 4)),
            "width and height must be greater than 0"
        );
        assert_eq!(
            invalid_reason(LumaFrame::new(&[0; 4], 4, 0)),
            "width and height must be greater than 0"
        );
        assert_eq!(
            invalid_reason(LumaFrame::new(&[0; 3], 2, 2)),
            "pixels.len() (3) must equal width * height (4)"
        );
        assert_eq!(
            invalid_reason(LumaFrame::new(&[0; 5], 2, 2)),
            "pixels.len() (5) must equal width * height (4)"
        );
    }

    #[test]
    fn a_frame_borrows_its_pixels() -> Result<(), QrError> {
        let pixels = [1, 2, 3, 4, 5, 6];
        let frame = LumaFrame::new(&pixels, 3, 2)?;
        assert_eq!((frame.width(), frame.height()), (3, 2));
        assert!(std::ptr::eq(frame.pixels(), pixels.as_slice()));
        Ok(())
    }

    #[test]
    fn an_image_checks_its_length_and_lends_a_frame() -> Result<(), QrError> {
        assert_eq!(
            invalid_reason(LumaImage::new(2, 2, vec![0; 3])),
            "pixels.len() (3) must equal width * height (4)"
        );
        let image = LumaImage::new(2, 1, vec![7, 9])?;
        assert_eq!(image.frame().pixels(), &[7, 9]);
        assert_eq!((image.frame().width(), image.frame().height()), (2, 1));
        Ok(())
    }
}
