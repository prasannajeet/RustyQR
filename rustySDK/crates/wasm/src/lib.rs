#![forbid(unsafe_code)]
//! `rusty-qr-wasm` — `wasm-bindgen` exports of the `RustyQR` core for browsers.
//!
//! Every function delegates to the core in one expression. Core errors become JavaScript
//! `Error` objects carrying the core's message. This crate holds no business logic.
//!
//! `ModelFiles` and `UrlRiskChecker` expose the URL risk check.
//!
//! This crate is a composition root. It names each adapter crate once: [`QR`] is the one reference to the
//! QR adapters (`rusty_qr_codec`), and [`WasmUrlRiskChecker::new`] the one reference to the model adapter
//! (`rusty_qr_risk_model`). The model's files arrive as named bytes, so a different adapter changes that
//! one line.

use std::sync::LazyLock;

use rusty_qr_core::risk::{ModelFiles, RiskChecker, RiskVerdict};
use rusty_qr_core::QrCodec;
use wasm_bindgen::prelude::*;

/// The QR codec every export uses, built on first use and shared.
static QR: LazyLock<QrCodec> = LazyLock::new(rusty_qr_codec::qr_codec);

/// Generates a QR code PNG for `content`, `size` pixels wide and high.
///
/// # Errors
///
/// Returns a JavaScript `Error` carrying the core's message if the content is empty or too
/// long, the size is out of range, or encoding fails.
#[wasm_bindgen(js_name = generatePng)]
pub fn generate_png(content: &str, size: u32) -> Result<Vec<u8>, JsError> {
    QR.generate_png(content, size).map_err(JsError::from)
}

/// Decodes the QR code in an encoded image (PNG or JPEG) and returns its content.
///
/// # Errors
///
/// Returns a JavaScript `Error` carrying the core's message if the bytes are not a supported
/// image or hold no readable QR code.
#[wasm_bindgen(js_name = decodeImage)]
pub fn decode_image(bytes: &[u8]) -> Result<String, JsError> {
    QR.decode(bytes).map(|scan| scan.content).map_err(JsError::from)
}

/// Returns the version of the Rust core library.
#[wasm_bindgen(js_name = libraryVersion)]
#[must_use]
pub fn library_version() -> String {
    rusty_qr_core::library_version()
}

/// A model's files, by file name, to load a `UrlRiskChecker` from. Exported to JavaScript as
/// `ModelFiles`: add every file the model download put in place, and the model takes what it needs.
#[wasm_bindgen(js_name = ModelFiles)]
#[derive(Default)]
pub struct WasmModelFiles {
    inner: ModelFiles,
}

#[wasm_bindgen(js_class = ModelFiles)]
impl WasmModelFiles {
    /// An empty set of files.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> WasmModelFiles {
        Self::default()
    }

    /// Adds one file, replacing any earlier file with the same name.
    pub fn add(&mut self, name: String, contents: Vec<u8>) {
        self.inner.insert(name, contents);
    }
}

/// The URL risk check, with its model loaded. Exported to JavaScript as `UrlRiskChecker`.
#[wasm_bindgen(js_name = UrlRiskChecker)]
pub struct WasmUrlRiskChecker {
    inner: RiskChecker,
}

#[wasm_bindgen(js_class = UrlRiskChecker)]
impl WasmUrlRiskChecker {
    /// Loads the model from `files` and flags scores at or above `threshold`, which comes from the
    /// model's evaluation. `files` is used up.
    ///
    /// # Errors
    ///
    /// Returns a JavaScript `Error` carrying the risk check's message if the threshold is out of range,
    /// a file the model needs is missing, or the files don't make a working model.
    #[wasm_bindgen(constructor)]
    pub fn new(files: WasmModelFiles, threshold: f32) -> Result<WasmUrlRiskChecker, JsError> {
        rusty_qr_risk_model::risk_checker(files.inner, threshold)
            .map(|inner| Self { inner })
            .map_err(JsError::from)
    }

    /// Assesses one URL. Returns the model's score when the URL is suspicious, and `undefined` when the
    /// check has nothing to warn about. There is no "safe" result.
    ///
    /// # Errors
    ///
    /// Returns a JavaScript `Error` carrying the risk check's message if the URL is empty or the model
    /// cannot score it.
    #[wasm_bindgen(js_name = assessUrl)]
    pub fn assess_url(&self, url: &str) -> Result<Option<f32>, JsError> {
        self.inner.assess(url).map(suspicious_score).map_err(JsError::from)
    }
}

/// The score of a suspicious verdict, or `None` when there is nothing to warn about.
fn suspicious_score(verdict: RiskVerdict) -> Option<f32> {
    match verdict {
        RiskVerdict::Suspicious { score } => Some(score.value()),
        RiskVerdict::NoWarning => None,
    }
}
