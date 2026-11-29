//! QR code generation rules: input checks and drawing, over the [`SymbolEncoder`] and [`ImageCodec`] ports.
//!
//! # Pipeline
//!
//! 1. **Validate** inputs (content non-empty, size in range).
//! 2. **Encode** content into a [`QrMatrix`] through the [`SymbolEncoder`] port. The adapter picks the version
//!    and segmentation, and decides what fits.
//! 3. **Render** the matrix in grayscale at the largest whole number of pixels per module that fits the
//!    requested size, quiet zone included, so every module has the same size.
//! 4. **Centre** the rendering on a white canvas of the requested dimensions.
//! 5. **Serialise** to PNG bytes through the [`ImageCodec`] port.

use crate::types::{QrConfig, QrErrorCorrection};
use crate::{ImageCodec, LumaImage, QrError, QrMatrix, SymbolEncoder};

/// Maximum output image size in pixels (width = height).
pub(crate) const MAX_SIZE: u32 = 4096;

/// Width of the quiet zone on each side, in modules (ISO/IEC 18004).
const QUIET_ZONE_MODULES: u32 = 4;

/// Error-correction level of [`crate::QrCodec::generate_png`] and [`crate::QrCodec::content_fits`].
pub(crate) const GENERATE_PNG_LEVEL: QrErrorCorrection = QrErrorCorrection::Medium;

/// Validates that `content` is not empty.
///
/// # Errors
///
/// * [`QrError::InvalidInput`] – `content` is empty.
fn validate_content(content: &str) -> Result<(), QrError> {
    if content.is_empty() {
        return Err(QrError::InvalidInput {
            reason: "content must not be empty".into(),
        });
    }
    Ok(())
}

/// Validates the common inputs shared by all generation functions.
///
/// # Errors
///
/// * [`QrError::InvalidInput`] – `content` is empty, or `size` is 0 or greater
///   than [`MAX_SIZE`].
fn validate_generate_inputs(content: &str, size: u32) -> Result<(), QrError> {
    validate_content(content)?;
    if size == 0 || size > MAX_SIZE {
        return Err(QrError::InvalidInput {
            reason: format!("size must be 1..={MAX_SIZE}, got {size}"),
        });
    }
    Ok(())
}

/// Generates the PNG for `content` at `config`: see [`crate::QrCodec::generate_with_config`].
pub(crate) fn generate(
    encoder: &dyn SymbolEncoder,
    images: &dyn ImageCodec,
    content: &str,
    config: QrConfig,
) -> Result<Vec<u8>, QrError> {
    validate_generate_inputs(content, config.size)?;
    let matrix = encoder.encode(content.as_bytes(), config.error_correction)?;
    images.encode_png(&render(&matrix, config.size)?)
}

/// Whether `content` fits at `level`: see [`crate::QrCodec::content_fits`].
pub(crate) fn content_fits(
    encoder: &dyn SymbolEncoder,
    content: &str,
    level: QrErrorCorrection,
) -> Result<bool, QrError> {
    validate_content(content)?;
    Ok(encoder.fits(content.as_bytes(), level))
}

/// Draws `matrix` on a white `size` x `size` canvas.
///
/// Modules are drawn at a whole number of pixels each; scaling by a fractional factor would give modules
/// uneven widths, which some decoders cannot read. Dark modules are 0 and everything else 255. The code is
/// centred, and the margin is at least the quiet zone.
///
/// # Errors
///
/// * [`QrError::InvalidInput`] – `size` is smaller than the code's width in modules plus the quiet zone.
fn render(matrix: &QrMatrix, size: u32) -> Result<LumaImage, QrError> {
    let modules = u32::try_from(matrix.width()).unwrap_or(u32::MAX);
    let modules_with_quiet_zone = modules.saturating_add(2 * QUIET_ZONE_MODULES);
    let pixels_per_module = size / modules_with_quiet_zone;
    if pixels_per_module == 0 {
        return Err(QrError::InvalidInput {
            reason: format!(
                "size {size} is too small for this content: its code is {modules_with_quiet_zone} modules wide \
                 with the quiet zone, so size must be at least {modules_with_quiet_zone}"
            ),
        });
    }

    // The quiet zone is the white canvas margin, so `QUIET_ZONE_MODULES` is its only source.
    let drawing = modules.saturating_mul(pixels_per_module);
    let margin = size.checked_sub(drawing).ok_or_else(|| QrError::ImageError {
        reason: format!("a {drawing} px drawing does not fit {size} px"),
    })?;
    let (canvas_px, module_px, offset) = (size as usize, pixels_per_module as usize, (margin / 2) as usize);

    let mut pixels = vec![u8::MAX; canvas_px * canvas_px];
    for (module_y, modules_in_row) in matrix.rows().enumerate() {
        let lines = pixels
            .chunks_exact_mut(canvas_px)
            .skip(offset + module_y * module_px)
            .take(module_px);
        for line in lines {
            for (module_x, _) in modules_in_row.iter().enumerate().filter(|&(_, &dark)| dark) {
                line.iter_mut()
                    .skip(offset + module_x * module_px)
                    .take(module_px)
                    .for_each(|pixel| *pixel = 0);
            }
        }
    }
    LumaImage::new(size, size, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    /// A version 1 sized symbol (21 modules) with only its top-left module dark.
    fn corner_matrix() -> TestResult<QrMatrix> {
        let mut dark = vec![false; 21 * 21];
        *dark.first_mut().ok_or("empty")? = true;
        Ok(QrMatrix::new(21, dark)?)
    }

    /// A symbol encoder that answers with one matrix and records the levels it was asked for.
    struct FixedEncoder {
        matrix: QrMatrix,
        levels: RefCell<Vec<QrErrorCorrection>>,
    }

    impl SymbolEncoder for FixedEncoder {
        fn encode(&self, _data: &[u8], level: QrErrorCorrection) -> Result<QrMatrix, QrError> {
            self.levels.borrow_mut().push(level);
            Ok(self.matrix.clone())
        }

        fn fits(&self, data: &[u8], level: QrErrorCorrection) -> bool {
            self.levels.borrow_mut().push(level);
            data.len() < 10
        }
    }

    /// An image codec that hands back the raw pixels as its "PNG", so tests can read what was drawn.
    struct RawCodec;

    impl ImageCodec for RawCodec {
        fn encode_png(&self, image: &LumaImage) -> Result<Vec<u8>, QrError> {
            Ok(image.pixels().to_vec())
        }

        fn decode_luma(&self, _bytes: &[u8]) -> Result<LumaImage, QrError> {
            Err(QrError::ImageError {
                reason: "not used".into(),
            })
        }
    }

    fn encoder() -> TestResult<FixedEncoder> {
        Ok(FixedEncoder {
            matrix: corner_matrix()?,
            levels: RefCell::default(),
        })
    }

    fn config(size: u32) -> QrConfig {
        QrConfig {
            size,
            error_correction: QrErrorCorrection::High,
        }
    }

    #[test]
    fn empty_content_and_out_of_range_sizes_are_invalid_input() -> TestResult {
        let encoder = encoder()?;
        for (content, size) in [("", 256), ("hello", 0), ("hello", MAX_SIZE + 1)] {
            let result = generate(&encoder, &RawCodec, content, config(size));
            assert!(
                matches!(result, Err(QrError::InvalidInput { .. })),
                "{content:?} at {size}: {result:?}"
            );
        }
        assert!(
            encoder.levels.borrow().is_empty(),
            "invalid input never reaches the encoder"
        );
        Ok(())
    }

    #[test]
    fn the_requested_level_reaches_the_encoder() -> TestResult {
        let encoder = encoder()?;
        generate(&encoder, &RawCodec, "hello", config(256))?;
        assert_eq!(*encoder.levels.borrow(), [QrErrorCorrection::High]);
        Ok(())
    }

    #[test]
    fn a_size_without_one_pixel_per_module_is_invalid_input() -> TestResult {
        // 21 modules plus 8 of quiet zone: 29 px is the smallest size.
        let encoder = encoder()?;
        let result = generate(&encoder, &RawCodec, "hello", config(28));
        assert!(matches!(result, Err(QrError::InvalidInput { .. })), "{result:?}");
        assert_eq!(generate(&encoder, &RawCodec, "hello", config(29))?.len(), 29 * 29);
        Ok(())
    }

    #[test]
    fn modules_are_whole_pixels_centred_on_white() -> TestResult {
        // 300 / 29 = 10 px per module, a 210 px drawing, 90 px of margin: 45 px each side.
        let pixels = generate(&encoder()?, &RawCodec, "hello", config(300))?;
        let at = |x: usize, y: usize| pixels.get(y * 300 + x).copied();
        for y in 0..300 {
            for x in 0..300 {
                let in_corner_module = (45..55).contains(&x) && (45..55).contains(&y);
                let expected = if in_corner_module { 0 } else { u8::MAX };
                assert_eq!(at(x, y), Some(expected), "pixel ({x}, {y})");
            }
        }
        Ok(())
    }

    #[test]
    fn content_fits_checks_the_content_then_asks_the_encoder() -> TestResult {
        let encoder = encoder()?;
        assert!(matches!(
            content_fits(&encoder, "", QrErrorCorrection::Low),
            Err(QrError::InvalidInput { .. })
        ));
        assert!(content_fits(&encoder, "short", QrErrorCorrection::Low)?);
        assert!(!content_fits(&encoder, "much too long", QrErrorCorrection::Quartile)?);
        assert_eq!(
            *encoder.levels.borrow(),
            [QrErrorCorrection::Low, QrErrorCorrection::Quartile]
        );
        Ok(())
    }
}
