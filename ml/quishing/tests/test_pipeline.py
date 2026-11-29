"""End to end: train.py then evaluate.py, offline, on a tiny model and made-up URLs.

This checks the plumbing (data in, files out, threshold rule, parity file), not the model's quality.
It runs on the CPU in well under a minute.
"""

import json

import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from transformers import BertConfig, BertModel

import evaluate
import quishing_data as data
import train

WORDS = ["http", "https", "www", "com", "org", "xyz", "top", "login", "verify", "secure", "account", "update", "news", "shop", "docs", "blog"]
CHARS = list("abcdefghijklmnopqrstuvwxyz0123456789")
PUNCTUATION = list(":/.-_?=&%#@+~")


def write_tiny_base(folder):
    """A random BERT with a small WordPiece vocabulary, laid out like the Hub base model."""
    folder.mkdir()
    vocab = ["[PAD]", "[UNK]", "[CLS]", "[SEP]", "[MASK]"] + WORDS + CHARS + PUNCTUATION + ["##" + c for c in CHARS]
    (folder / "vocab.txt").write_text("\n".join(vocab) + "\n")
    config = BertConfig(
        vocab_size=len(vocab),
        hidden_size=32,
        num_hidden_layers=2,
        num_attention_heads=2,
        intermediate_size=64,
        max_position_embeddings=data.MAX_TOKENS,
    )
    BertModel(config).save_pretrained(folder)


def synthetic_rows(count):
    rows = []
    for n in range(count):
        if n % 2:
            rows.append((f"http://secure-login{n}.verify{n}.xyz/account/update?id={n}", "phishing"))
        else:
            rows.append((f"https://www.news{n}.com/docs/blog{n}", "legitimate"))
    return rows


def write_dataset(folder, rows):
    folder.mkdir()
    half = len(rows) // 2
    for name, part in (("train.parquet", rows[:half]), ("test.parquet", rows[half:])):
        urls, statuses = zip(*part)
        pq.write_table(pa.table({"url": list(urls), "status": list(statuses)}), folder / name)


@pytest.fixture(scope="module")
def trained(tmp_path_factory):
    root = tmp_path_factory.mktemp("pipeline")
    write_tiny_base(root / "base")
    write_dataset(root / "data", synthetic_rows(800))
    out = root / "out"
    common = ["--data-dir", str(root / "data"), "--out", str(out)]
    assert train.main(["--base-model", str(root / "base"), "--epochs", "3", "--cpu", "--learning-rate", "1e-3", *common]) == 0
    assert evaluate.main(["--skip-baseline", *common]) == 0
    return out


def test_train_writes_the_files_the_app_loads(trained):
    model_dir = trained / "model"
    for name in ("model.safetensors", "tokenizer.json", "config.json", "training.json", "parity.json"):
        assert (model_dir / name).is_file(), name
    config = json.loads((model_dir / "config.json").read_text())
    assert config["id2label"] == {"0": "legitimate", "1": "phishing"}


def test_eval_report_holds_the_threshold_and_test_numbers(trained):
    report = json.loads((trained / "eval.json").read_text())
    model = report["model"]
    assert 0.0 < model["threshold"] <= 1.0
    assert model["validation"]["false_positive_rate"] <= report["max_false_positive_rate"]
    assert report["baseline"] is None
    assert report["dataset"]["revision"] == data.DATASET_REVISION
    # The made-up URLs are trivially separable, so the plumbing should give a near-perfect model.
    assert model["test_roc_auc"] > 0.95


def test_parity_file_has_labelled_urls_and_one_past_the_token_cap(trained):
    parity = json.loads((trained / "model" / "parity.json").read_text())
    labelled = [case for case in parity["urls"] if case["label"]]
    assert len(labelled) == 5
    assert {case["label"] for case in labelled} == {"phishing", "legitimate"}
    assert parity["urls"][-1]["label"] is None
    assert len(parity["urls"][-1]["url"]) > 1000
    assert all(0.0 <= case["score"] <= 1.0 for case in parity["urls"])


def test_parity_file_records_the_limits_the_model_was_trained_with(trained):
    parity = json.loads((trained / "model" / "parity.json").read_text())
    assert parity["max_tokens"] == data.MAX_TOKENS
    assert parity["max_url_bytes"] == data.MAX_URL_BYTES
