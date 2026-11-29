"""Picks the warning threshold and measures the model, beside a BERT-base baseline.

The threshold is the lowest score at which at most 2% of the legitimate URLs in the validation split
get a warning. The test split is only used to report how that threshold does on domains the model
has never seen. Scoring runs on the CPU in float32, like the phone.

Usage (from the repo root, after train.py):

    python ml/quishing/evaluate.py                 # also scores the baseline (a 440 MB download)
    python ml/quishing/evaluate.py --skip-baseline
    python ml/quishing/evaluate.py --smoke         # after train.py --smoke

Writes ml/quishing/out/eval.json, and parity.json into the model folder: a few test URLs with the
scores PyTorch gives them, which the Rust real-model test checks the app's model adapter against.
"""

import argparse
import json
import sys
from pathlib import Path

import numpy as np
import torch
from transformers import AutoModelForSequenceClassification, AutoTokenizer

import metrics
import quishing_data as data

HERE = Path(__file__).resolve().parent
DEFAULT_OUT = HERE / "out"
MAX_FALSE_POSITIVE_RATE = 0.02
PARITY_PHISHING = 3
PARITY_LEGITIMATE = 2


def score(model_ref, revision, phishing_label, urls, batch_size=64):
    """Phishing probabilities for the URLs, in the given order."""
    tokenizer = AutoTokenizer.from_pretrained(model_ref, revision=revision)
    model = AutoModelForSequenceClassification.from_pretrained(model_ref, revision=revision).eval()
    label_index = {label: int(index) for index, label in model.config.id2label.items()}
    if phishing_label not in label_index:
        raise ValueError(f"{model_ref} has no '{phishing_label}' label: {model.config.id2label}")
    phishing_index = label_index[phishing_label]
    scores = []
    with torch.no_grad():
        for start in range(0, len(urls), batch_size):
            batch = tokenizer(
                urls[start : start + batch_size],
                truncation=True,
                max_length=data.MAX_TOKENS,
                padding=True,
                return_tensors="pt",
            )
            probabilities = torch.softmax(model(**batch).logits.float(), dim=-1)[:, phishing_index]
            scores.extend(probabilities.tolist())
    return np.asarray(scores, dtype=np.float32)


def measure(model_ref, revision, phishing_label, splits, max_fpr):
    validation_urls = [example.url for example in splits.validation]
    validation_labels = np.array([example.label == data.PHISHING for example in splits.validation])
    test_urls = [example.url for example in splits.test]
    test_labels = np.array([example.label == data.PHISHING for example in splits.test])

    validation_scores = score(model_ref, revision, phishing_label, validation_urls)
    threshold = metrics.threshold_for_fpr(validation_scores, validation_labels, max_fpr)
    test_scores = score(model_ref, revision, phishing_label, test_urls)
    result = {
        "model": str(model_ref),
        "revision": revision,
        "threshold": threshold,
        "validation": metrics.at_threshold(validation_scores, validation_labels, threshold),
        "test": metrics.at_threshold(test_scores, test_labels, threshold),
        "test_roc_auc": metrics.roc_auc(test_scores, test_labels),
        "test_at_fixed_thresholds": metrics.threshold_table(test_scores, test_labels),
    }
    return result, test_scores


def parity_cases(splits, test_scores, threshold):
    """A few labelled test URLs with PyTorch's scores, plus one long enough to hit the token cap."""
    picked, wanted = [], {data.PHISHING: PARITY_PHISHING, 1 - data.PHISHING: PARITY_LEGITIMATE}
    for example, value in zip(splits.test, test_scores):
        if wanted.get(example.label, 0) > 0:
            wanted[example.label] -= 1
            picked.append({"url": example.url, "label": data.LABELS[example.label], "score": float(value)})
    # The limits the model was trained and scored with. The Rust parity test checks the app uses the same ones.
    return {
        "threshold": threshold,
        "max_tokens": data.MAX_TOKENS,
        "max_url_bytes": data.MAX_URL_BYTES,
        "urls": picked,
    }


def long_case(model_dir, splits):
    """A test URL padded past the token cap, so the parity check covers truncation too."""
    if not splits.test:
        return None
    url = splits.test[0].url.rstrip("/") + "/" + "/".join(f"segment{n}" for n in range(200))
    value = score(model_dir, None, "phishing", [url])[0]
    return {"url": url, "label": None, "score": float(value)}


def parse_args(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--smoke", action="store_true", help="evaluate on the same 1%% sample train.py --smoke used")
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT, help="the folder train.py wrote (default: ml/quishing/out)")
    parser.add_argument("--skip-baseline", action="store_true", help="don't download and score the BERT-base baseline")
    parser.add_argument("--max-fpr", type=float, default=MAX_FALSE_POSITIVE_RATE)
    parser.add_argument("--data-dir", type=Path, help="local folder with train.parquet and test.parquet (offline runs)")
    return parser.parse_args(argv)


def main(argv=None):
    args = parse_args(argv)
    model_dir = args.out / "model"
    if not (model_dir / "model.safetensors").is_file():
        print(f"No model in {model_dir}. Run train.py first.", file=sys.stderr)
        return 1

    splits = data.load_splits(data_dir=args.data_dir, smoke=args.smoke)
    ours, test_scores = measure(model_dir, None, "phishing", splits, args.max_fpr)
    ours["model"] = "out/model"

    baseline = None
    if not args.skip_baseline:
        baseline, _ = measure(
            data.BASELINE_MODEL, data.BASELINE_MODEL_REVISION, data.BASELINE_PHISHING_LABEL, splits, args.max_fpr
        )

    within_target = ours["test"]["false_positive_rate"] <= args.max_fpr
    report = {
        "max_false_positive_rate": args.max_fpr,
        "smoke": args.smoke,
        "dataset": {
            "repo": data.DATASET_REPO,
            "revision": data.DATASET_REVISION,
            "license": data.DATASET_LICENSE,
            "citation": data.DATASET_CITATION,
            "splits": data.describe(splits),
        },
        "model": ours,
        "baseline": baseline,
        "test_fpr_within_target": within_target,
    }
    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / "eval.json").write_text(json.dumps(report, indent=2) + "\n")

    parity = parity_cases(splits, test_scores, ours["threshold"])
    extra = long_case(model_dir, splits)
    if extra:
        parity["urls"].append(extra)
    (model_dir / "parity.json").write_text(json.dumps(parity, indent=2) + "\n")

    test = ours["test"]
    print(f"Threshold {ours['threshold']:.6f} (at most {args.max_fpr:.0%} false positives on validation)")
    print(
        f"Test: precision {test['precision']:.3f}, recall {test['recall']:.3f}, "
        f"false positives {test['false_positive_rate']:.2%}, ROC AUC {ours['test_roc_auc']:.4f}"
    )
    if baseline:
        base = baseline["test"]
        print(
            f"Baseline: precision {base['precision']:.3f}, recall {base['recall']:.3f}, "
            f"false positives {base['false_positive_rate']:.2%}, ROC AUC {baseline['test_roc_auc']:.4f}"
        )
    if not within_target:
        print(
            f"Warning: {test['false_positive_rate']:.2%} false positives on test is over the "
            f"{args.max_fpr:.0%} target. publish.py won't publish this model without --force.",
            file=sys.stderr,
        )
    print(f"Wrote {args.out / 'eval.json'} and {model_dir / 'parity.json'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
