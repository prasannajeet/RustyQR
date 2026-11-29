#![forbid(unsafe_code)]
//! `rusty-qr-risk-model` — the URL risk model: the adapter behind the risk domain's port.
//!
//! This crate implements the [`UrlRiskModel`] port from `rusty_qr_core::risk` with a fine-tuned BERT
//! sequence classifier. It runs on the CPU through [Candle](https://github.com/huggingface/candle) and
//! tokenizes with the Hugging Face `tokenizers` crate. It is the only crate in the workspace that
//! imports either library or knows the model's file format.
//!
//! The rest of the workspace sees only domain types. [`risk_checker`] takes the model's files as
//! [`ModelFiles`] and returns the core's [`RiskChecker`], so the FFI and wasm exports name this crate
//! once, at the line that builds the checker. A model in another format or on another runtime is a new
//! adapter crate with the same function, and that line is the only other change.
//!
//! The model is read from bytes ([`WEIGHTS_FILE`], [`TOKENIZER_FILE`], [`CONFIG_FILE`]), so it needs no
//! filesystem and runs the same way on Android, iOS and in the browser. The rules (input limits, the
//! threshold) stay in the core's risk domain; this crate only turns a URL into a score.

use candle_core::{DType, Device, IndexOp, Tensor};
use candle_nn::{Linear, Module, VarBuilder};
use candle_transformers::models::bert::{BertModel, Config};
use rusty_qr_core::risk::{ModelFiles, RiskChecker, RiskError, RiskPolicy, RiskScore, UrlRiskModel};
use serde::Deserialize;
use tokenizers::{Tokenizer, TruncationParams};

/// The most tokens one URL becomes, including the `[CLS]` and `[SEP]` markers. Longer URLs are
/// truncated by the tokenizer; scoring cost grows with this number.
pub const MAX_TOKENS: usize = 128;

/// The model weights, in safetensors format, laid out as a Hugging Face `BertForSequenceClassification`.
pub const WEIGHTS_FILE: &str = "model.safetensors";

/// The Hugging Face tokenizer definition.
pub const TOKENIZER_FILE: &str = "tokenizer.json";

/// The Hugging Face model config: the BERT shape and the `id2label` map.
pub const CONFIG_FILE: &str = "config.json";

/// The label in `config.json`'s `id2label` that the model's phishing probability is read from.
const PHISHING_LABEL: &str = "phishing";

/// The part of a Hugging Face `config.json` this crate reads besides the BERT shape.
#[derive(Deserialize)]
struct LabelConfig {
    id2label: std::collections::HashMap<String, String>,
}

/// The risk check, loaded from `files` and judged against `threshold`.
///
/// This is the one function the FFI and wasm exports call: it validates the threshold, loads the model
/// and wires both into the core's [`RiskChecker`].
///
/// # Errors
///
/// Returns [`RiskError::InvalidScore`] if `threshold` is not in `0.0..=1.0`, and any error [`load`]
/// returns.
pub fn risk_checker(files: ModelFiles, threshold: f32) -> Result<RiskChecker, RiskError> {
    let policy = RiskPolicy::new(threshold)?;
    Ok(RiskChecker::new(Box::new(load(files)?), policy))
}

/// Loads the model from its three files.
///
/// # Errors
///
/// Returns [`RiskError::InvalidInput`] if a file is missing, if `config.json` or `tokenizer.json`
/// cannot be parsed, or if the config has no `phishing` label, and [`RiskError::ModelFailed`] if the
/// weights do not match the config.
pub fn load(mut files: ModelFiles) -> Result<BertUrlRiskModel, RiskError> {
    let weights = files.take(WEIGHTS_FILE)?;
    let tokenizer = files.take(TOKENIZER_FILE)?;
    let config = files.take(CONFIG_FILE)?;
    BertUrlRiskModel::from_bytes(weights, &tokenizer, &config)
}

/// A BERT sequence classifier that scores URLs on the CPU.
pub struct BertUrlRiskModel {
    bert: BertModel,
    pooler: Linear,
    classifier: Linear,
    tokenizer: Tokenizer,
    phishing_index: usize,
}

impl BertUrlRiskModel {
    /// Loads a model saved in the Hugging Face `BertForSequenceClassification` layout.
    ///
    /// `config_json` must name a `phishing` label in `id2label`; its index is the class whose
    /// probability becomes the score.
    ///
    /// # Errors
    ///
    /// Returns [`RiskError::InvalidInput`] if `config_json` or `tokenizer_json` cannot be parsed, or the
    /// config has no `phishing` label, and [`RiskError::ModelFailed`] if the weights do not match the
    /// config.
    fn from_bytes(weights: Vec<u8>, tokenizer_json: &[u8], config_json: &[u8]) -> Result<Self, RiskError> {
        let config: Config = serde_json::from_slice(config_json).map_err(|e| invalid_input("config.json", &e))?;
        let labels: LabelConfig = serde_json::from_slice(config_json).map_err(|e| invalid_input("config.json", &e))?;
        let phishing_index = phishing_index(&labels)?;

        let mut tokenizer = Tokenizer::from_bytes(tokenizer_json).map_err(|e| invalid_input("tokenizer.json", &*e))?;
        tokenizer
            .with_truncation(Some(TruncationParams {
                max_length: MAX_TOKENS,
                ..TruncationParams::default()
            }))
            .map_err(|e| invalid_input("tokenizer.json", &*e))?;

        let device = Device::Cpu;
        let vb = VarBuilder::from_buffered_safetensors(weights, DType::F32, &device).map_err(|e| model_failed(&e))?;
        let bert = BertModel::load(vb.clone(), &config).map_err(|e| model_failed(&e))?;
        let pooler = candle_nn::linear(config.hidden_size, config.hidden_size, vb.pp("bert.pooler.dense"))
            .map_err(|e| model_failed(&e))?;
        let classifier = candle_nn::linear(config.hidden_size, labels.id2label.len(), vb.pp("classifier"))
            .map_err(|e| model_failed(&e))?;

        Ok(Self {
            bert,
            pooler,
            classifier,
            tokenizer,
            phishing_index,
        })
    }

    /// The token ids the model sees for `url`, including `[CLS]` and `[SEP]`, cut to [`MAX_TOKENS`].
    ///
    /// # Errors
    ///
    /// Returns [`RiskError::ModelFailed`] if the tokenizer fails.
    pub fn token_ids(&self, url: &str) -> Result<Vec<u32>, RiskError> {
        self.tokenizer
            .encode(url, true)
            .map(|encoding| encoding.get_ids().to_vec())
            .map_err(|e| RiskError::ModelFailed { reason: e.to_string() })
    }

    /// Runs the classifier and returns the phishing probability.
    fn phishing_probability(&self, ids: &[u32]) -> candle_core::Result<f32> {
        let input = Tensor::new(ids, &Device::Cpu)?.unsqueeze(0)?;
        let token_types = input.zeros_like()?;
        let hidden = self.bert.forward(&input, &token_types, None)?;
        // BertForSequenceClassification: the [CLS] vector goes through the pooler (dense + tanh), then
        // the classifier, then a softmax over the labels.
        let cls = hidden.i((.., 0, ..))?;
        let pooled = self.pooler.forward(&cls)?.tanh()?;
        let logits = self.classifier.forward(&pooled)?;
        let probabilities = candle_nn::ops::softmax_last_dim(&logits)?;
        probabilities.squeeze(0)?.get(self.phishing_index)?.to_scalar::<f32>()
    }
}

impl UrlRiskModel for BertUrlRiskModel {
    fn score(&self, url: &str) -> Result<RiskScore, RiskError> {
        let ids = self.token_ids(url)?;
        let probability = self.phishing_probability(&ids).map_err(|e| model_failed(&e))?;
        RiskScore::new(probability)
    }
}

/// The index of the `phishing` label in `id2label`.
fn phishing_index(labels: &LabelConfig) -> Result<usize, RiskError> {
    let (index, _) = labels
        .id2label
        .iter()
        .find(|(_, label)| label.eq_ignore_ascii_case(PHISHING_LABEL))
        .ok_or_else(|| RiskError::InvalidInput {
            reason: format!("config.json has no \"{PHISHING_LABEL}\" label in id2label"),
        })?;
    let index: usize = index.parse().map_err(|e| invalid_input("config.json id2label", &e))?;
    if index >= labels.id2label.len() {
        return Err(RiskError::InvalidInput {
            reason: format!(
                "config.json labels the {PHISHING_LABEL} class {index}, but has only {} labels",
                labels.id2label.len()
            ),
        });
    }
    Ok(index)
}

fn invalid_input(what: &str, error: &dyn std::fmt::Display) -> RiskError {
    RiskError::InvalidInput {
        reason: format!("{what}: {error}"),
    }
}

fn model_failed(error: &candle_core::Error) -> RiskError {
    RiskError::ModelFailed {
        reason: error.to_string(),
    }
}
