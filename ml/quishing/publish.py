"""Publishes the trained model to the Hugging Face Hub and pins that exact upload for the app.

1. Checks eval.json: a full run (not --smoke) whose threshold kept test false positives in target.
2. Writes the model card (README.md) and copies eval.json into the model folder.
3. Uploads the folder to the Hub repo you name.
4. Writes ml/quishing/model.lock.json: the Hub commit, the threshold, and the SHA-256 of each file
   the app downloads. Commit that file; the fetch script reads it.

The upload needs a Hugging Face write token in the HF_TOKEN environment variable. It is read from
there and nowhere else: never put it on the command line or in a file in the repo.

Usage (from the repo root, after train.py and evaluate.py):

    python ml/quishing/publish.py --repo-id <your-hf-username>/rustyqr-url-risk --dry-run
    HF_TOKEN=hf_... python ml/quishing/publish.py --repo-id <your-hf-username>/rustyqr-url-risk

--dry-run writes the model card so you can read it, and uploads nothing.
"""

import argparse
import json
import os
import sys
from pathlib import Path

import quishing_data as data

HERE = Path(__file__).resolve().parent
DEFAULT_OUT = HERE / "out"
LOCK_PATH = HERE / "model.lock.json"
APP_FILES = ("model.safetensors", "tokenizer.json", "config.json")
UPLOAD_FILES = APP_FILES + ("tokenizer_config.json", "README.md", "eval.json", "training.json", "parity.json")
TOKEN_VARIABLE = "HF_TOKEN"


class PublishError(Exception):
    pass


def load_eval(out, force):
    path = out / "eval.json"
    if not path.is_file():
        raise PublishError(f"No {path}. Run evaluate.py first.")
    report = json.loads(path.read_text())
    if report["smoke"]:
        raise PublishError("eval.json is from a --smoke run. Train and evaluate on the full data first.")
    if not report["test_fpr_within_target"] and not force:
        rate = report["model"]["test"]["false_positive_rate"]
        raise PublishError(
            f"Test false positives are {rate:.2%}, over the {report['max_false_positive_rate']:.0%} target. "
            "Fix the model, or pass --force to publish it anyway."
        )
    return report


def percent(value):
    return f"{value * 100:.1f}%"


def metrics_row(name, result):
    test = result["test"]
    return (
        f"| {name} | {result['threshold']:.4f} | {percent(test['precision'])} | {percent(test['recall'])} | "
        f"{percent(test['false_positive_rate'])} | {result['test_roc_auc']:.4f} |"
    )


def model_card(report, training, repo_id):
    model = report["model"]
    splits = report["dataset"]["splits"]
    rows = [metrics_row("This model (BERT-mini, 11M parameters)", model)]
    baseline_note = ""
    if report.get("baseline"):
        rows.append(metrics_row(f"[{data.BASELINE_MODEL}](https://huggingface.co/{data.BASELINE_MODEL}) (BERT-base, 110M)", report["baseline"]))
        baseline_note = (
            "\nThe baseline gets its own threshold, chosen the same way. It may have seen some of these URLs during its own "
            "training,\nso its numbers may be flattering.\n"
        )
    return f"""---
license: apache-2.0
language: en
base_model: {data.BASE_MODEL}
datasets:
- {data.DATASET_REPO}
pipeline_tag: text-classification
tags:
- phishing
- quishing
- url-classification
- candle
---

# RustyQR URL risk model

A small BERT that scores how likely a URL is to be a phishing link. The [RustyQR](https://github.com/prasannajeet/RustyQR)
app runs it on the phone, through [Candle](https://github.com/huggingface/candle), to warn about a scanned QR code before
the link is opened. Nothing leaves the device.

It reads the URL text only. It never visits the page, so it knows nothing about what the page shows, who registered the
domain or how old it is.

## Using it

The output is two classes, `legitimate` and `phishing`. RustyQR shows a warning when the `phishing` probability is at
or above **{model['threshold']:.6f}**, and shows nothing otherwise. It never tells the user a link is safe.

```python
from transformers import pipeline

classify = pipeline("text-classification", model="{repo_id}", top_k=None)
classify("http://paypa1-login.example.xyz/verify")
```

Inputs are lowercased and cut to {data.MAX_TOKENS} tokens. The app also trims the URL and cuts it to
{data.MAX_URL_BYTES} bytes first.

## How well it works

Measured on the test split: {splits['test']['total']} URLs from registered domains the model never saw in training.
The threshold was chosen on the validation split as the lowest score that warns on at most
{percent(report['max_false_positive_rate'])} of legitimate URLs.

| Model | Threshold | Precision | Recall | False positives | ROC AUC |
|---|---|---|---|---|---|
{chr(10).join(rows)}
{baseline_note}
## Training

- Base model: [{data.BASE_MODEL}](https://huggingface.co/{data.BASE_MODEL}) at `{data.BASE_MODEL_REVISION[:12]}`, Apache 2.0.
- Data: [{data.DATASET_REPO}](https://huggingface.co/datasets/{data.DATASET_REPO}) at `{data.DATASET_REVISION[:12]}`, {data.DATASET_LICENSE}.
  Only the `url` and `status` columns are used.
- Cleaning: exact duplicates dropped ({splits['duplicates_dropped']}), and URLs labelled both ways dropped
  ({splits['conflicting_urls_dropped']}).
- Split: by registered domain, about 70/15/15, so no domain is in two splits. The dataset's own random split is not used:
  a random split can put URLs from the same site on both sides, and then the test measures memory instead of detection.
  Train {splits['train']['total']}, validation {splits['validation']['total']}, test {splits['test']['total']}.
- {training['epochs']:g} epochs, learning rate {training['learning_rate']:g}, batch size {training['batch_size']},
  best epoch by validation ROC AUC, seed {training['seed']}. Trained on {training['device']} with torch
  {training['versions']['torch']} and transformers {training['versions']['transformers']}.

The code is in [`ml/quishing/`](https://github.com/prasannajeet/RustyQR/tree/main/ml/quishing).

## Limits

- The URLs were collected in 2020. Phishing changes quickly, so expect it to miss newer tricks.
- It only judges the URL text. A clean-looking link on a compromised site gets a low score.
- A warning means "be careful", not "this is phishing". No warning means nothing.

## Credit

The training data is the dataset from:

> {data.DATASET_CITATION}

shared on the Hub by pirocheto under {data.DATASET_LICENSE}.
"""


def upload(model_dir, repo_id, private, token):
    from huggingface_hub import HfApi  # imported here so --dry-run and the tests need no Hub access

    api = HfApi(token=token)
    api.create_repo(repo_id, repo_type="model", private=private, exist_ok=True)
    info = api.upload_folder(
        repo_id=repo_id,
        repo_type="model",
        folder_path=str(model_dir),
        allow_patterns=list(UPLOAD_FILES),
        commit_message="Upload the RustyQR URL risk model",
    )
    return info.oid


def lock_for(model_dir, repo_id, revision, threshold):
    files = {}
    for name in APP_FILES:
        path = model_dir / name
        files[name] = {"sha256": data.sha256_of(path), "size": path.stat().st_size}
    return {"repo_id": repo_id, "revision": revision, "threshold": threshold, "files": files}


def parse_args(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--repo-id", required=True, help="the Hub model repo, <user-or-org>/<name>")
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT, help="the folder train.py and evaluate.py wrote")
    parser.add_argument("--private", action="store_true", help="create the Hub repo as private")
    parser.add_argument("--force", action="store_true", help="publish even if test false positives are over target")
    parser.add_argument("--dry-run", action="store_true", help="write the model card and upload nothing")
    parser.add_argument("--lock", type=Path, default=LOCK_PATH, help=argparse.SUPPRESS)
    return parser.parse_args(argv)


def main(argv=None):
    args = parse_args(argv)
    if args.repo_id.count("/") != 1:
        print(f"--repo-id must look like <user>/<name>, got {args.repo_id!r}", file=sys.stderr)
        return 2
    model_dir = args.out / "model"
    try:
        report = load_eval(args.out, args.force)
        training = json.loads((model_dir / "training.json").read_text())
    except (PublishError, FileNotFoundError) as error:
        print(error, file=sys.stderr)
        return 1

    (model_dir / "README.md").write_text(model_card(report, training, args.repo_id))
    (model_dir / "eval.json").write_text((args.out / "eval.json").read_text())
    threshold = report["model"]["threshold"]

    if args.dry_run:
        print(f"Wrote {model_dir / 'README.md'}. Would upload: {', '.join(UPLOAD_FILES)}")
        print(json.dumps(lock_for(model_dir, args.repo_id, "<commit after upload>", threshold), indent=2))
        return 0

    token = os.environ.get(TOKEN_VARIABLE)
    if not token:
        print(
            f"{TOKEN_VARIABLE} is not set. Create a write token at https://huggingface.co/settings/tokens, then run "
            f"`export {TOKEN_VARIABLE}=hf_...` in this shell (not in a file in the repo) and try again.",
            file=sys.stderr,
        )
        return 2

    revision = upload(model_dir, args.repo_id, args.private, token)
    lock = lock_for(model_dir, args.repo_id, revision, threshold)
    args.lock.write_text(json.dumps(lock, indent=2) + "\n")
    print(f"Published https://huggingface.co/{args.repo_id}/tree/{revision}")
    print(f"Wrote {args.lock}. Commit it so the fetch script downloads this exact model.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
