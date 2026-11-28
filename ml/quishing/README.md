# Quishing model tooling

Python scripts for the on-device URL risk check (the "quishing" check). They run on a developer machine and never ship
in the apps. Gradle, Cargo and CI don't touch this folder.

```mermaid
flowchart LR
  TRAIN["train.py<br/>fine-tunes BERT-mini"]
  EVAL["evaluate.py<br/>threshold + metrics"]
  PUB["publish.py<br/>uploads to the Hub"]
  LOCK["model.lock.json<br/>commit, threshold, SHA-256"]
  APP["fetch script<br/>app build"]
  TRAIN -->|"out/model/"| EVAL
  EVAL -->|"out/eval.json"| PUB
  PUB --> LOCK
  LOCK --> APP
```

## Train and publish the model

You need Python 3.12 or newer (numpy 2.5 needs it) and a few GB of disk. No GPU is needed. On an Apple Silicon Mac,
training uses its GPU (MPS) by itself; `--cpu` turns that off.

1. Make a virtual environment and install the pinned packages:

   ```bash
   python3 -m venv .venv-quishing && source .venv-quishing/bin/activate
   pip install -r ml/quishing/requirements.txt
   ```

2. Check the whole pipeline on 1% of the data first. It's quick, and it catches setup problems before the long run:

   ```bash
   python ml/quishing/train.py --smoke && python ml/quishing/evaluate.py --smoke --skip-baseline
   ```

3. Train on all of it:

   ```bash
   python ml/quishing/train.py
   ```

   It prints the validation ROC AUC at the end. 1.0 is perfect, 0.5 is guessing.

4. Pick the threshold and measure the model:

   ```bash
   python ml/quishing/evaluate.py
   ```

   This also downloads and scores a BERT-base baseline (about 440 MB). Add `--skip-baseline` to leave it out. Read
   the printed line for the test split: **false positives** must be 2% or less, and **recall** is how many phishing
   URLs get a warning at that threshold.

5. Check that Candle, which the app runs, gives the same scores as PyTorch:

   ```bash
   RUSTYQR_RISK_MODEL_DIR=ml/quishing/out/model \
     cargo test --manifest-path rustySDK/Cargo.toml -p rusty-qr-risk-candle --features real-model --test real_model
   ```

6. Preview the model card, then publish. The upload needs a Hugging Face **write** token
   ([create one here](https://huggingface.co/settings/tokens)) in the `HF_TOKEN` environment variable:

   ```bash
   python ml/quishing/publish.py --repo-id <your-hf-username>/rustyqr-url-risk --dry-run
   export HF_TOKEN=hf_...
   python ml/quishing/publish.py --repo-id <your-hf-username>/rustyqr-url-risk
   ```

7. Commit `ml/quishing/model.lock.json`. It pins the exact upload, so every build downloads the same model.

8. Download it into the apps and the web demo:

   ```bash
   scripts/fetch-model.sh
   ```

Everything except the lock file goes to `ml/quishing/out/`, which git ignores. The weights never go into git.

## Environment variables

| Variable | Used by | Needed |
|---|---|---|
| `HF_TOKEN` | `publish.py`, to upload the model | Only to publish. Read from the environment only, never from a file or a flag |
| `RUSTYQR_RISK_MODEL_DIR` | The Rust `real_model` test and the benchmarks | Only for those |

Training and evaluation need no token: the base model, the dataset and the baseline are public.

## What the scripts decide

| Choice | Value | Where |
|---|---|---|
| Base model | `google/bert_uncased_L-4_H-256_A-4`, about 11M parameters, Apache 2.0, pinned to a Hub commit | `quishing_data.py` |
| Data | `pirocheto/phishing-url`, 11,430 URLs, CC-BY-4.0, pinned to a Hub commit, files checked by SHA-256 | `quishing_data.py` |
| Cleaning | Exact duplicates dropped, and every copy of a URL labelled both ways | `quishing_data.clean` |
| Split | 70/15/15 by registered domain, so no site is in two splits. The dataset's own split isn't used | `quishing_data.split_by_domain` |
| Input | Trimmed, cut to 2,048 bytes, then to 128 tokens, the same as the app | `quishing_data.prepare_url` |
| Training | 4 epochs, learning rate 1e-4, batch 32, best epoch by validation ROC AUC | `train.py` |
| Threshold | The lowest score that warns on at most 2% of legitimate validation URLs | `metrics.threshold_for_fpr` |

The tests check each of these without a network or a GPU, including a full train and evaluate run on a tiny model:

```bash
cd ml/quishing && python -m pytest
```

## Offline runs

`train.py` and `evaluate.py` take `--base-model <folder>` and `--data-dir <folder>` (holding `train.parquet` and
`test.parquet`) to run without the Hub, for example on a machine that can't reach it. Files from `--data-dir` aren't
checksummed.

## Test fixture

`make_test_fixture.py` builds the tiny random-weight BERT in
`rustySDK/crates/risk-candle/tests/fixtures/tiny-bert/`. It has the same files as the real model
(`model.safetensors`, `tokenizer.json`, `config.json`), so the adapter tests load it with the same code.
It also writes `expected_scores.json`, the scores an independent NumPy implementation of the model
gives, which the Rust tests compare against Candle.

```bash
pip install -r ml/quishing/requirements-fixture.txt
python ml/quishing/make_test_fixture.py rustySDK/crates/risk-candle/tests/fixtures/tiny-bert
```

The output is deterministic (fixed seed), so rerunning it changes no files unless the script changes.
It needs no network and no API key.

## Credit

The training data is from Hannousse, A., & Yahiouche, S. (2021). Towards benchmark datasets for machine learning based
website phishing detection: An experimental study. *Engineering Applications of Artificial Intelligence*, 104, 104347,
shared on the Hub as `pirocheto/phishing-url` under CC-BY-4.0.
