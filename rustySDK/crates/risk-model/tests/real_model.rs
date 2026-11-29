//! Checks this adapter against `PyTorch` on a trained model, outside the normal test run.
//!
//! `ml/quishing/evaluate.py` writes `parity.json` next to the model: a few labelled test URLs, one
//! URL past the token cap, the scores `PyTorch` gives them, the chosen threshold and the input limits
//! the model was trained with. This test loads the same files through the adapter and expects the same
//! scores, verdicts and limits.
//!
//! ```bash
//! RUSTYQR_RISK_MODEL_DIR=ml/quishing/out/model \
//!   cargo test -p rusty-qr-risk-model --features real-model --test real_model
//! ```
#![cfg(feature = "real-model")]

use std::path::{Path, PathBuf};

use rusty_qr_core::risk::{ModelFiles, RiskVerdict, UrlRiskModel, MAX_URL_BYTES};
use rusty_qr_risk_model::{load, risk_checker, CONFIG_FILE, MAX_TOKENS, TOKENIZER_FILE, WEIGHTS_FILE};
use serde::Deserialize;

/// Both sides run in f32, but in a different order of operations.
const TOLERANCE: f32 = 1e-4;

#[derive(Deserialize)]
struct Parity {
    threshold: f32,
    max_tokens: usize,
    max_url_bytes: usize,
    urls: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    url: String,
    score: f32,
}

fn model_dir() -> Result<PathBuf, String> {
    std::env::var_os("RUSTYQR_RISK_MODEL_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| "set RUSTYQR_RISK_MODEL_DIR to the folder evaluate.py wrote parity.json into".to_owned())
}

/// The model's files from `dir`, under the names the adapter looks for.
fn files(dir: &Path) -> std::io::Result<ModelFiles> {
    let mut files = ModelFiles::default();
    for name in [WEIGHTS_FILE, TOKENIZER_FILE, CONFIG_FILE] {
        files.insert(name.to_owned(), std::fs::read(dir.join(name))?);
    }
    Ok(files)
}

#[test]
fn the_adapter_matches_pytorch_on_the_trained_model() -> Result<(), Box<dyn std::error::Error>> {
    let dir = model_dir()?;
    let parity: Parity = serde_json::from_slice(&std::fs::read(dir.join("parity.json"))?)?;
    assert!(!parity.urls.is_empty(), "parity.json has no URLs");
    assert_eq!(parity.max_tokens, MAX_TOKENS, "token cap: training vs the app");
    assert_eq!(parity.max_url_bytes, MAX_URL_BYTES, "URL byte cut: training vs the app");

    let model = load(files(&dir)?)?;
    let checker = risk_checker(files(&dir)?, parity.threshold)?;
    for case in &parity.urls {
        let score = model.score(&case.url)?.value();
        assert!(
            (score - case.score).abs() < TOLERANCE,
            "{}: adapter {score}, pytorch {}",
            case.url,
            case.score
        );
        // A score this close to the threshold may fall either side of it; the score check covers it.
        if (case.score - parity.threshold).abs() > TOLERANCE {
            let suspicious = matches!(checker.assess(&case.url)?, RiskVerdict::Suspicious { .. });
            assert_eq!(suspicious, case.score >= parity.threshold, "{}", case.url);
        }
    }
    Ok(())
}
