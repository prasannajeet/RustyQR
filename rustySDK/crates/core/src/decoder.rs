//! QR code reading rules: input checks over the [`SymbolReader`] and [`ImageCodec`] ports.
//!
//! Two paths:
//! - [`decode`] – PNG or JPEG bytes, turned into grayscale by the [`ImageCodec`].
//! - [`decode_from_raw`] – a camera's grayscale plane, read in place with no copy.
//!
//! Both end in the [`SymbolReader`].

use crate::types::ScanResult;
use crate::{ImageCodec, LumaFrame, QrError, SymbolReader};

/// Reads the first QR code in PNG or JPEG `image_data`: see [`crate::QrCodec::decode`].
pub(crate) fn decode(
    reader: &dyn SymbolReader,
    images: &dyn ImageCodec,
    image_data: &[u8],
) -> Result<ScanResult, QrError> {
    if image_data.is_empty() {
        return Err(QrError::InvalidInput {
            reason: "image_data must not be empty".into(),
        });
    }
    let image = images.decode_luma(image_data)?;
    read(reader, image.frame())
}

/// Reads the first QR code in a raw grayscale frame: see [`crate::QrCodec::decode_from_raw`].
pub(crate) fn decode_from_raw(
    reader: &dyn SymbolReader,
    pixels: &[u8],
    width: u32,
    height: u32,
) -> Result<ScanResult, QrError> {
    read(reader, LumaFrame::new(pixels, width, height)?)
}

fn read(reader: &dyn SymbolReader, frame: LumaFrame<'_>) -> Result<ScanResult, QrError> {
    reader.read(frame).map(|content| ScanResult { content })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LumaImage;
    use std::cell::Cell;

    /// A reader that reports the size of every frame it gets and finds "found" in it.
    #[derive(Default)]
    struct SizeReader {
        calls: Cell<usize>,
    }

    impl SymbolReader for SizeReader {
        fn read(&self, frame: LumaFrame<'_>) -> Result<String, QrError> {
            self.calls.set(self.calls.get() + 1);
            Ok(format!("found in {}x{}", frame.width(), frame.height()))
        }
    }

    /// A codec that turns any bytes into a 2 x 3 image, or fails when told to.
    struct FixedCodec {
        fails: bool,
    }

    impl ImageCodec for FixedCodec {
        fn encode_png(&self, _image: &LumaImage) -> Result<Vec<u8>, QrError> {
            Err(QrError::ImageError {
                reason: "not used".into(),
            })
        }

        fn decode_luma(&self, _bytes: &[u8]) -> Result<LumaImage, QrError> {
            if self.fails {
                return Err(QrError::ImageError {
                    reason: "not an image".into(),
                });
            }
            LumaImage::new(2, 3, vec![0; 6])
        }
    }

    #[test]
    fn empty_image_data_is_invalid_input_and_never_decoded() {
        let reader = SizeReader::default();
        let result = decode(&reader, &FixedCodec { fails: false }, &[]);
        assert!(
            matches!(&result, Err(QrError::InvalidInput { reason }) if reason == "image_data must not be empty"),
            "{result:?}"
        );
        assert_eq!(reader.calls.get(), 0);
    }

    #[test]
    fn the_decoded_image_reaches_the_reader() -> Result<(), QrError> {
        let result = decode(&SizeReader::default(), &FixedCodec { fails: false }, b"bytes")?;
        assert_eq!(result.content, "found in 2x3");
        Ok(())
    }

    #[test]
    fn a_codec_error_comes_back_unchanged() {
        let result = decode(&SizeReader::default(), &FixedCodec { fails: true }, b"bytes");
        assert!(matches!(result, Err(QrError::ImageError { .. })), "{result:?}");
    }

    #[test]
    fn a_bad_raw_frame_never_reaches_the_reader() {
        let reader = SizeReader::default();
        for (pixels, width, height) in [(&[][..], 0, 0), (&[0; 4][..], 0, 4), (&[0; 3][..], 2, 2)] {
            let result = decode_from_raw(&reader, pixels, width, height);
            assert!(matches!(result, Err(QrError::InvalidInput { .. })), "{result:?}");
        }
        assert_eq!(reader.calls.get(), 0);
    }

    #[test]
    fn a_raw_frame_reaches_the_reader() -> Result<(), QrError> {
        let result = decode_from_raw(&SizeReader::default(), &[0; 12], 4, 3)?;
        assert_eq!(result.content, "found in 4x3");
        Ok(())
    }
}
