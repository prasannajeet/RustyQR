//! [`QrCodec`]: generation and scanning, wired to their adapters.

use crate::types::{QrConfig, ScanResult};
use crate::{decoder, encoder, ImageCodec, QrError, SymbolEncoder, SymbolReader};

/// Generates and reads QR codes. Core's rules for both, over three ports: a [`SymbolEncoder`], a
/// [`SymbolReader`] and an [`ImageCodec`].
///
/// Build one with its adapters at the composition root and share it: it holds no mutable state, so
/// one instance serves concurrent calls.
#[must_use]
pub struct QrCodec {
    encoder: Box<dyn SymbolEncoder + Send + Sync>,
    reader: Box<dyn SymbolReader + Send + Sync>,
    images: Box<dyn ImageCodec + Send + Sync>,
}

impl QrCodec {
    /// A codec over these adapters.
    pub fn new(
        encoder: Box<dyn SymbolEncoder + Send + Sync>,
        reader: Box<dyn SymbolReader + Send + Sync>,
        images: Box<dyn ImageCodec + Send + Sync>,
    ) -> Self {
        Self {
            encoder,
            reader,
            images,
        }
    }

    /// Generates a QR code PNG from the given text content, at error-correction level M.
    ///
    /// The output image is square; both width and height equal `size`. The QR
    /// code is drawn at the largest whole number of pixels per module that fits
    /// `size` together with its quiet zone, so every module is the same size and
    /// the code stays scannable. It is centred on a white background. The pixels left over after the whole
    /// modules (`size % (modules + 8)`) widen the margin beyond the quiet zone, so the code and its quiet zone
    /// can fill as little as about half the image when `size` is just under twice the code's width; a version 40
    /// code at 512 px fills about 70%, with about 35 modules of extra white on each side.
    ///
    /// # Arguments
    ///
    /// * `content` – The text to encode. Must not be empty.
    /// * `size`    – Output image side length in pixels. Must be in `1..=4096`,
    ///   and at least the code's width in modules plus 8 (the quiet zone), which
    ///   is 29 for the smallest code and 185 for the largest.
    ///
    /// # Errors
    ///
    /// * [`QrError::InvalidInput`] – `content` is empty, `size` is 0 or greater
    ///   than 4096, or `size` is too small for one pixel per module.
    /// * [`QrError::ContentTooLong`] – The content exceeds the capacity of the
    ///   largest QR code at the chosen error-correction level.
    /// * [`QrError::EncodingFailed`] – The symbol encoder could not build the code.
    /// * [`QrError::ImageError`] – The PNG serialisation step failed.
    pub fn generate_png(&self, content: &str, size: u32) -> Result<Vec<u8>, QrError> {
        self.generate_with_config(
            content,
            QrConfig {
                size,
                error_correction: encoder::GENERATE_PNG_LEVEL,
            },
        )
    }

    /// Generates a QR code PNG from the given text content with custom configuration.
    ///
    /// `config.size` sets the side of the square image and `config.error_correction` the level. See
    /// [`QrCodec::generate_png`] for how the code is drawn at that size.
    ///
    /// # Errors
    ///
    /// The same as [`QrCodec::generate_png`], at `config.error_correction`.
    pub fn generate_with_config(&self, content: &str, config: QrConfig) -> Result<Vec<u8>, QrError> {
        encoder::generate(self.encoder.as_ref(), self.images.as_ref(), content, config)
    }

    /// Reports whether [`QrCodec::generate_png`] can encode `content` (error-correction level M).
    ///
    /// `true` guarantees generation at any size in `185..=4096` (a version 40 code at one pixel per module).
    /// `Ok(false)` exactly when [`QrCodec::generate_png`], for any valid size, would return
    /// [`QrError::ContentTooLong`]. It builds no symbol and no image, so it is cheap enough to call per keystroke.
    ///
    /// # Errors
    ///
    /// * [`QrError::InvalidInput`] – `content` is empty.
    pub fn content_fits(&self, content: &str) -> Result<bool, QrError> {
        encoder::content_fits(self.encoder.as_ref(), content, encoder::GENERATE_PNG_LEVEL)
    }

    /// Decodes a QR code from PNG or JPEG image bytes.
    ///
    /// The image is decoded to grayscale and scanned for a QR code. Only the first one found is read.
    /// Images over [`crate::MAX_DECODE_DIMENSION`] pixels on a side, or needing more memory than the image
    /// codec allows, are rejected before their pixels are allocated.
    ///
    /// # Errors
    ///
    /// * [`QrError::InvalidInput`] – `image_data` is empty.
    /// * [`QrError::ImageError`] – The bytes could not be decoded as an image, or the image is over the
    ///   decoder's limits.
    /// * [`QrError::DecodingFailed`] – No QR code was found in the image, or the one found could not be read.
    pub fn decode(&self, image_data: &[u8]) -> Result<ScanResult, QrError> {
        decoder::decode(self.reader.as_ref(), self.images.as_ref(), image_data)
    }

    /// Decodes a QR code from a raw grayscale pixel buffer.
    ///
    /// This is the **camera frame path**: the caller passes the Y (luma) plane, packed row by row with no
    /// padding, and it is read in place with no PNG round trip and no copy.
    ///
    /// # Errors
    ///
    /// * [`QrError::InvalidInput`] – `pixels` is empty, `width` or `height` is zero, or `pixels.len()` is not
    ///   `width * height`.
    /// * [`QrError::DecodingFailed`] – No QR code was found in the frame, or the one found could not be read.
    pub fn decode_from_raw(&self, pixels: &[u8], width: u32, height: u32) -> Result<ScanResult, QrError> {
        decoder::decode_from_raw(self.reader.as_ref(), pixels, width, height)
    }
}
