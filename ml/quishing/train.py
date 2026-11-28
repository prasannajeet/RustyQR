"""Fine-tunes BERT-mini to score URLs for phishing.

The model learns from the training split, Trainer keeps the epoch with the best ROC AUC on the
validation split, and the result is saved in the three files the app loads (model.safetensors,
tokenizer.json, config.json) plus the tokenizer files transformers users expect.

Usage (from the repo root):

    pip install -r ml/quishing/requirements.txt
    python ml/quishing/train.py --smoke     # 1% of the data, one epoch: checks the pipeline in a minute
    python ml/quishing/train.py             # the real run

Then run evaluate.py to pick the threshold and measure the model. Nothing here needs an API key:
the base model and the dataset are public.
"""

import argparse
import json
import platform
import sys
import time
from pathlib import Path

import numpy as np
import torch
import transformers
from safetensors import safe_open
from transformers import (
    AutoModelForSequenceClassification,
    AutoTokenizer,
    DataCollatorWithPadding,
    Trainer,
    TrainingArguments,
    set_seed,
)

import quishing_data as data
from metrics import roc_auc

HERE = Path(__file__).resolve().parent
DEFAULT_OUT = HERE / "out"
SEED = 20261128

# Google's suggested range for the small BERTs is learning rate 3e-4 to 3e-5, batch 8 to 128,
# 4 epochs. These are the middle of it; change them with the flags below.
EPOCHS = 4
LEARNING_RATE = 1e-4
BATCH_SIZE = 32


class UrlDataset(torch.utils.data.Dataset):
    """Tokenized URLs and their labels. Padding happens per batch, in the collator."""

    def __init__(self, examples, tokenizer):
        self.encodings = tokenizer(
            [example.url for example in examples], truncation=True, max_length=data.MAX_TOKENS
        )
        self.labels = [example.label for example in examples]

    def __len__(self):
        return len(self.labels)

    def __getitem__(self, index):
        item = {key: values[index] for key, values in self.encodings.items()}
        item["labels"] = self.labels[index]
        return item


def phishing_probabilities(logits):
    logits = np.asarray(logits, dtype=np.float64)
    shifted = np.exp(logits - logits.max(axis=-1, keepdims=True))
    return (shifted / shifted.sum(axis=-1, keepdims=True))[:, data.PHISHING]


def compute_metrics(prediction):
    logits, labels = prediction
    labels = np.asarray(labels)
    scores = phishing_probabilities(logits)
    return {
        "roc_auc": roc_auc(scores, labels == data.PHISHING),
        "accuracy": float(((scores >= 0.5) == (labels == data.PHISHING)).mean()),
    }


def load_base(base_model):
    """The base model and its tokenizer, at the pinned revision when it is the Hub model."""
    revision = data.BASE_MODEL_REVISION if base_model == data.BASE_MODEL else None
    tokenizer = AutoTokenizer.from_pretrained(base_model, revision=revision, do_lower_case=True)
    model = AutoModelForSequenceClassification.from_pretrained(
        base_model,
        revision=revision,
        num_labels=len(data.LABELS),
        id2label=dict(enumerate(data.LABELS)),
        label2id={label: index for index, label in enumerate(data.LABELS)},
    )
    return tokenizer, model


def check_export(model_dir):
    """Fails early if the saved files are not what the Rust adapter loads."""
    for name in ("model.safetensors", "tokenizer.json", "config.json"):
        if not (model_dir / name).is_file():
            raise RuntimeError(f"{name} was not written to {model_dir}")
    with safe_open(model_dir / "model.safetensors", framework="np") as weights:
        keys = set(weights.keys())
    for key in ("bert.embeddings.word_embeddings.weight", "bert.pooler.dense.weight", "classifier.weight"):
        if key not in keys:
            raise RuntimeError(f"model.safetensors has no {key}; the Rust adapter needs it")
    id2label = json.loads((model_dir / "config.json").read_text())["id2label"]
    if id2label.get(str(data.PHISHING)) != "phishing":
        raise RuntimeError(f"config.json id2label is {id2label}; class {data.PHISHING} must be 'phishing'")


def parse_args(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--smoke", action="store_true", help="1%% of the data and one epoch")
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT, help="output folder (default: ml/quishing/out)")
    parser.add_argument("--epochs", type=float, default=None, help=f"default {EPOCHS}, or 1 with --smoke")
    parser.add_argument("--learning-rate", type=float, default=LEARNING_RATE)
    parser.add_argument("--batch-size", type=int, default=BATCH_SIZE)
    parser.add_argument("--cpu", action="store_true", help="train on the CPU even if a GPU or Apple MPS is available")
    parser.add_argument("--base-model", default=data.BASE_MODEL, help="Hub id or local folder (offline runs)")
    parser.add_argument("--data-dir", type=Path, help="local folder with train.parquet and test.parquet (offline runs)")
    return parser.parse_args(argv)


def main(argv=None):
    args = parse_args(argv)
    epochs = args.epochs if args.epochs is not None else (1 if args.smoke else EPOCHS)
    set_seed(SEED)

    splits = data.load_splits(data_dir=args.data_dir, smoke=args.smoke)
    summary = data.describe(splits)
    print(json.dumps(summary, indent=2))

    tokenizer, model = load_base(args.base_model)
    train_set = UrlDataset(splits.train, tokenizer)
    validation_set = UrlDataset(splits.validation, tokenizer)

    training_args = TrainingArguments(
        output_dir=str(args.out / "checkpoints"),
        num_train_epochs=epochs,
        learning_rate=args.learning_rate,
        per_device_train_batch_size=args.batch_size,
        per_device_eval_batch_size=args.batch_size * 2,
        weight_decay=0.01,
        warmup_steps=0.1,  # a float below 1 is a share of all steps
        eval_strategy="epoch",
        save_strategy="epoch",
        save_total_limit=1,
        load_best_model_at_end=True,
        metric_for_best_model="roc_auc",
        greater_is_better=True,
        logging_steps=50,
        report_to="none",
        seed=SEED,
        data_seed=SEED,
        use_cpu=args.cpu,
    )
    trainer = Trainer(
        model=model,
        args=training_args,
        train_dataset=train_set,
        eval_dataset=validation_set,
        processing_class=tokenizer,
        data_collator=DataCollatorWithPadding(tokenizer),
        compute_metrics=compute_metrics,
    )

    started = time.monotonic()
    trainer.train()
    minutes = (time.monotonic() - started) / 60
    best = trainer.evaluate()  # the best epoch is loaded back at the end of training

    model_dir = args.out / "model"
    trainer.model.save_pretrained(model_dir)
    tokenizer.model_max_length = data.MAX_TOKENS  # so transformers users get the app's cap by default
    tokenizer.save_pretrained(model_dir)
    check_export(model_dir)

    record = {
        "base_model": args.base_model,
        "base_model_revision": data.BASE_MODEL_REVISION if args.base_model == data.BASE_MODEL else None,
        "dataset": data.DATASET_REPO,
        "dataset_revision": data.DATASET_REVISION,
        "smoke": args.smoke,
        "epochs": epochs,
        "learning_rate": args.learning_rate,
        "batch_size": args.batch_size,
        "max_tokens": data.MAX_TOKENS,
        "seed": SEED,
        "device": str(trainer.args.device),
        "minutes": round(minutes, 1),
        "validation_roc_auc": best["eval_roc_auc"],
        "splits": summary,
        "versions": {
            "python": platform.python_version(),
            "torch": torch.__version__,
            "transformers": transformers.__version__,
        },
    }
    (model_dir / "training.json").write_text(json.dumps(record, indent=2) + "\n")
    print(f"\nSaved to {model_dir} after {minutes:.1f} min. Validation ROC AUC {best['eval_roc_auc']:.4f}.")
    print("Next: python ml/quishing/evaluate.py" + (" --smoke" if args.smoke else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())
