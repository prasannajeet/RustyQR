//! QR symbols: the grid of modules a code is drawn from, and the ports that build and read them.
//!
//! Core decides what is valid and how a symbol is drawn. Which version and segmentation hold the data,
//! and how a symbol is found in a photo, belong to the [`SymbolEncoder`] and [`SymbolReader`] adapters.

use crate::{LumaFrame, QrError, QrErrorCorrection};

/// A QR symbol: a square grid of dark and light modules, without the quiet zone.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct QrMatrix {
    width: usize,
    dark: Vec<bool>,
}

impl QrMatrix {
    /// A symbol `width` modules square. `dark` holds `width * width` modules row by row, `true` for dark.
    ///
    /// # Errors
    ///
    /// [`QrError::EncodingFailed`] if `width` is zero or `dark` does not hold `width * width` modules.
    pub fn new(width: usize, dark: Vec<bool>) -> Result<Self, QrError> {
        if width == 0 || width.checked_mul(width) != Some(dark.len()) {
            return Err(QrError::EncodingFailed {
                reason: format!("a {width}-module symbol needs {width}² modules, got {}", dark.len()),
            });
        }
        Ok(Self { width, dark })
    }

    /// Width and height in modules.
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// The rows of modules, top to bottom, each `true` where the module is dark.
    pub fn rows(&self) -> impl Iterator<Item = &[bool]> {
        self.dark.chunks_exact(self.width)
    }
}

/// Builds QR symbols. The port for the symbol encoder.
///
/// [`SymbolEncoder::fits`] and [`SymbolEncoder::encode`] must agree: `fits` is `false` exactly when
/// `encode` returns [`QrError::ContentTooLong`].
pub trait SymbolEncoder {
    /// The smallest symbol that holds `data` at `level`.
    ///
    /// # Errors
    ///
    /// [`QrError::ContentTooLong`] if `data` does not fit the largest symbol (version 40) at `level`, and
    /// [`QrError::EncodingFailed`] if the symbol cannot be built for any other reason.
    fn encode(&self, data: &[u8], level: QrErrorCorrection) -> Result<QrMatrix, QrError>;

    /// Whether [`SymbolEncoder::encode`] can hold `data` at `level`, without building the symbol. Cheap
    /// enough to call on every keystroke.
    fn fits(&self, data: &[u8], level: QrErrorCorrection) -> bool;
}

/// Finds a QR symbol in a grayscale frame and reads its text. The port for the symbol reader.
pub trait SymbolReader {
    /// The text of the first symbol found in `frame`.
    ///
    /// # Errors
    ///
    /// [`QrError::DecodingFailed`] if no symbol is found, or the one found cannot be read.
    fn read(&self, frame: LumaFrame<'_>) -> Result<String, QrError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_matrix_must_be_square_and_not_empty() {
        for (width, modules) in [(0, 0), (2, 3), (2, 5), (3, 4)] {
            let result = QrMatrix::new(width, vec![false; modules]);
            assert!(
                matches!(result, Err(QrError::EncodingFailed { .. })),
                "{width} wide, {modules} modules: {result:?}"
            );
        }
    }

    #[test]
    fn rows_run_top_to_bottom() -> Result<(), QrError> {
        let matrix = QrMatrix::new(2, vec![true, false, false, true])?;
        let rows: Vec<&[bool]> = matrix.rows().collect();
        assert_eq!(rows, [[true, false].as_slice(), [false, true].as_slice()]);
        Ok(())
    }
}
