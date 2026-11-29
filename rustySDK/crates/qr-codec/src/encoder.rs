//! [`KanjiFreeEncoder`]: core's [`SymbolEncoder`] port over the `qrcode` crate.

use qrcode::{Color, EcLevel, QrCode};
use rusty_qr_core::{QrError, QrErrorCorrection, QrMatrix, SymbolEncoder};

use crate::segment;

/// Builds QR symbols with `qrcode`, choosing the segmentation itself so UTF-8 text is never put in Kanji
/// mode, which other scanners would show garbled. See the `segment` module for the capacity decision.
#[derive(Debug, Clone, Copy, Default)]
pub struct KanjiFreeEncoder;

impl SymbolEncoder for KanjiFreeEncoder {
    fn encode(&self, data: &[u8], level: QrErrorCorrection) -> Result<QrMatrix, QrError> {
        let level = ec_level(level);
        // `encode_bits` is the capacity decision, shared with `fits`. `QrCode::with_bits` cannot fail on capacity,
        // because the bits already fit their version.
        let bits = segment::encode_bits(data, level).ok_or_else(|| QrError::ContentTooLong {
            reason: format!(
                "{} UTF-8 bytes do not fit a version 40 QR code at level {level:?}",
                data.len()
            ),
        })?;
        let code = QrCode::with_bits(bits, level).map_err(|e| QrError::EncodingFailed { reason: e.to_string() })?;
        let dark = code.to_colors().into_iter().map(|color| color == Color::Dark).collect();
        QrMatrix::new(code.width(), dark)
    }

    fn fits(&self, data: &[u8], level: QrErrorCorrection) -> bool {
        segment::encode_bits(data, ec_level(level)).is_some()
    }
}

/// `qrcode`'s name for `level`.
pub(crate) fn ec_level(level: QrErrorCorrection) -> EcLevel {
    match level {
        QrErrorCorrection::Low => EcLevel::L,
        QrErrorCorrection::Medium => EcLevel::M,
        QrErrorCorrection::Quartile => EcLevel::Q,
        QrErrorCorrection::High => EcLevel::H,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    /// The app's size: what the Kotlin and Swift callers pass.
    const APP_SIZE: u32 = 512;

    #[test]
    fn every_version_round_trips_at_the_app_size() -> TestResult {
        // Fullest text of each version at level M: 'a' runs are one byte segment, so length alone picks the version.
        let mut fullest = [0_usize; 40];
        for length in 1..=2331 {
            let bits = segment::encode_bits(&b"a".repeat(length), EcLevel::M).ok_or("must fit")?;
            let qrcode::Version::Normal(number) = bits.version() else {
                return Err("expected a normal version".into());
            };
            let slot = fullest
                .get_mut(usize::try_from(number - 1)?)
                .ok_or("version out of range")?;
            *slot = length;
        }
        let codec = crate::qr_codec();
        for (index, &length) in fullest.iter().enumerate() {
            assert!(length > 0, "no sample for version {}", index + 1);
            let text = "a".repeat(length);
            let png = codec.generate_png(&text, APP_SIZE)?;
            assert_eq!(
                codec.decode(&png)?.content,
                text,
                "version {} ({length} bytes) must scan at {APP_SIZE} px",
                index + 1
            );
        }
        Ok(())
    }

    #[test]
    fn the_matrix_is_the_code_qrcode_builds() -> TestResult {
        let matrix = KanjiFreeEncoder.encode(b"hello", QrErrorCorrection::Medium)?;
        assert_eq!(matrix.width(), 21);
        // The top row of the top-left finder pattern: 7 dark modules, then the light separator.
        let top: &[bool] = matrix.rows().next().ok_or("no rows")?;
        assert_eq!(
            top.get(..8),
            Some([true, true, true, true, true, true, true, false].as_slice())
        );
        Ok(())
    }

    #[test]
    fn fits_and_encode_agree_at_the_capacity_edge() {
        for (level, capacity) in [
            (QrErrorCorrection::Low, 2953),
            (QrErrorCorrection::Medium, 2331),
            (QrErrorCorrection::Quartile, 1663),
            (QrErrorCorrection::High, 1273),
        ] {
            for length in [capacity, capacity + 1] {
                let data = b"a".repeat(length);
                let encoded = KanjiFreeEncoder.encode(&data, level);
                assert_eq!(
                    KanjiFreeEncoder.fits(&data, level),
                    encoded.is_ok(),
                    "{length} bytes at {level:?}"
                );
                if length > capacity {
                    assert!(matches!(encoded, Err(QrError::ContentTooLong { .. })), "{encoded:?}");
                }
            }
        }
    }
}
