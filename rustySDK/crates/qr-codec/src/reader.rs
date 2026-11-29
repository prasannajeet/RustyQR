//! [`GridReader`]: core's [`SymbolReader`] port over the `rqrr` crate.

use rusty_qr_core::{LumaFrame, QrError, SymbolReader};

/// Finds QR grids with `rqrr` and reads the first one.
#[derive(Debug, Clone, Copy, Default)]
pub struct GridReader;

impl SymbolReader for GridReader {
    /// # Performance
    ///
    /// `prepare_from_greyscale` invokes the closure once per pixel (O(width×height)).
    /// With `rqrr`'s default features off, as this crate builds it, this copies
    /// each pixel into `rqrr`'s own buffer. `rqrr`'s optional `img` feature
    /// (`GrayImage::from_raw` + `PreparedImage::prepare`) would avoid that copy at
    /// the cost of taking ownership of a `Vec<u8>`.
    fn read(&self, frame: LumaFrame<'_>) -> Result<String, QrError> {
        let w = frame.width() as usize;
        let pixels = frame.pixels();
        // Unreachable fallback: a `LumaFrame` holds exactly w * h pixels, and rqrr calls fill only with x < w and
        // y < h.
        let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(w, frame.height() as usize, |x, y| {
            pixels.get(y * w + x).copied().unwrap_or(0)
        });

        let grids = prepared.detect_grids();
        let grid = grids.first().ok_or_else(|| QrError::DecodingFailed {
            reason: "no QR code found in image".into(),
        })?;

        let (_, content) = grid
            .decode()
            .map_err(|e| QrError::DecodingFailed { reason: e.to_string() })?;
        Ok(content)
    }
}
