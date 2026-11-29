"""Dataset loading, cleaning and the train/validation/test split for the quishing model.

Everything that decides which URLs the model learns from and which it is judged on lives here,
so train.py and evaluate.py cannot disagree about it. The split is a pure function of the data:
no random state, nothing saved between runs.
"""

import hashlib
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import urlsplit

import pyarrow.parquet as pq
import tldextract

# --- Pinned sources -------------------------------------------------------------------------------
# Each revision is a Hub commit hash, so the inputs never change under us. The parquet hashes are the
# LFS SHA-256 sums the Hub reports for those files at that commit.

DATASET_REPO = "pirocheto/phishing-url"
DATASET_REVISION = "1375d450d4540205ac11781b807249c9509739cd"
DATASET_FILES = {
    "data/train.parquet": "79a776a41e7f5c8a51d24ec6802284887fbdee296c5e09e8d881fc6c4852cc43",
    "data/test.parquet": "8131f6e48b58136dac0222b419104d19d7d47938483d0a458403113750222a07",
}
DATASET_LICENSE = "CC-BY-4.0"
DATASET_CITATION = (
    "Hannousse, A., & Yahiouche, S. (2021). Towards benchmark datasets for machine learning based "
    "website phishing detection: An experimental study. Engineering Applications of Artificial "
    "Intelligence, 104, 104347. https://doi.org/10.1016/j.engappai.2021.104347"
)

BASE_MODEL = "google/bert_uncased_L-4_H-256_A-4"
BASE_MODEL_REVISION = "387825ce42dbb39b87911cdf8e383ee3b25184f8"

# Reported beside ours, never shipped. BERT-base, about 110M parameters, MIT licence.
BASELINE_MODEL = "darshan8950/phishing_url_detection_BERT"
BASELINE_MODEL_REVISION = "626dd4d02c6f1fdd3752b25ccd5fda2748598bf2"
BASELINE_PHISHING_LABEL = "Not Safe"

# --- Labels and input limits ----------------------------------------------------------------------

LABELS = ("legitimate", "phishing")  # index = class id; the Rust adapter finds "phishing" by name
PHISHING = LABELS.index("phishing")

# Both must match the Rust constants of the same names. evaluate.py records them in parity.json, and the Rust
# real_model test fails if the app's differ.
MAX_TOKENS = 128  # rustySDK/crates/risk-model
MAX_URL_BYTES = 2048  # rustySDK/crates/core/src/risk

# --- Split ------------------------------------------------------------------------------------------

SPLIT_SALT = "rustyqr-quishing-v1"
TRAIN_SHARE = 0.70
VALIDATION_SHARE = 0.15  # the rest is the test split
SMOKE_SHARE = 0.01

_EXTRACT = tldextract.TLDExtract(suffix_list_urls=())  # the bundled public suffix list, no network


@dataclass(frozen=True)
class Example:
    url: str
    label: int  # index into LABELS
    domain: str


@dataclass(frozen=True)
class Splits:
    train: list
    validation: list
    test: list
    duplicates_dropped: int
    conflicts_dropped: int


def sha256_of(path):
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def download_dataset(cache_dir=None):
    """Downloads the pinned parquet files and checks their SHA-256 sums. Returns their paths."""
    from huggingface_hub import hf_hub_download  # imported here so the tests need no Hub access

    paths = []
    for filename, expected in DATASET_FILES.items():
        path = Path(
            hf_hub_download(
                repo_id=DATASET_REPO,
                filename=filename,
                repo_type="dataset",
                revision=DATASET_REVISION,
                cache_dir=cache_dir,
            )
        )
        actual = sha256_of(path)
        if actual != expected:
            raise ValueError(f"{filename}: SHA-256 is {actual}, expected {expected}")
        paths.append(path)
    return paths


def local_dataset(data_dir):
    """The same two parquet files from a local folder (offline runs and tests). Not checksummed."""
    paths = [Path(data_dir) / Path(name).name for name in DATASET_FILES]
    missing = [str(path) for path in paths if not path.is_file()]
    if missing:
        raise FileNotFoundError(f"missing: {', '.join(missing)}")
    return paths


def read_rows(paths):
    """Reads (url, status) pairs from the parquet files, ignoring the 87 feature columns."""
    rows = []
    for path in paths:
        table = pq.read_table(path, columns=["url", "status"])
        rows.extend(zip(table.column("url").to_pylist(), table.column("status").to_pylist()))
    return rows


def prepare_url(url):
    """What the app feeds the model: trimmed, then cut to MAX_URL_BYTES on a character boundary.

    Mirrors rusty_qr_core::risk::assess, so training sees the same text the phone scores.
    """
    encoded = url.strip().encode("utf-8")[:MAX_URL_BYTES]
    return encoded.decode("utf-8", errors="ignore")


def registered_domain(url):
    """The registrable domain ("example.co.uk"), or the bare host for IPs and single labels."""
    extracted = _EXTRACT(url)
    if extracted.top_domain_under_public_suffix:
        return extracted.top_domain_under_public_suffix.lower()
    host = urlsplit(url if "://" in url else f"http://{url}").hostname
    return (host or url).lower()


def clean(rows):
    """Drops exact duplicate URLs, and every copy of a URL that carries both labels.

    Returns the kept examples, the number of duplicates dropped and the number of conflicting URLs.
    """
    labels_by_url = {}
    for url, status in rows:
        if status not in LABELS:
            raise ValueError(f"unexpected status {status!r} for {url!r}")
        labels_by_url.setdefault(prepare_url(url), []).append(LABELS.index(status))

    examples, duplicates, conflicts = [], 0, 0
    for url, labels in labels_by_url.items():
        if not url:
            continue
        if len(set(labels)) > 1:
            conflicts += 1
            continue
        duplicates += len(labels) - 1
        examples.append(Example(url=url, label=labels[0], domain=registered_domain(url)))
    return examples, duplicates, conflicts


def _bucket(text):
    """A stable number in [0, 1) for a string."""
    digest = hashlib.sha256(f"{SPLIT_SALT}:{text}".encode("utf-8")).digest()
    return int.from_bytes(digest[:8], "big") / 2**64


def split_by_domain(examples):
    """Assigns whole registered domains to train, validation or test, so no domain is in two splits."""
    train, validation, test = [], [], []
    for example in examples:
        bucket = _bucket(example.domain)
        if bucket < TRAIN_SHARE:
            train.append(example)
        elif bucket < TRAIN_SHARE + VALIDATION_SHARE:
            validation.append(example)
        else:
            test.append(example)
    order = lambda example: example.url  # noqa: E731 - same order on every run
    return sorted(train, key=order), sorted(validation, key=order), sorted(test, key=order)


def smoke_sample(examples):
    """About 1% of the examples, chosen by a hash of the URL, for a fast end-to-end run."""
    return [example for example in examples if _bucket(f"smoke:{example.url}") < SMOKE_SHARE]


def load_splits(data_dir=None, smoke=False):
    """Downloads (or reads) the dataset, cleans it and splits it. The one entry point the scripts use."""
    paths = local_dataset(data_dir) if data_dir else download_dataset()
    examples, duplicates, conflicts = clean(read_rows(paths))
    train, validation, test = split_by_domain(examples)
    if smoke:
        train, validation, test = smoke_sample(train), smoke_sample(validation), smoke_sample(test)
    return Splits(train, validation, test, duplicates, conflicts)


def describe(splits):
    """Counts per split and label, for logs and eval.json."""

    def counts(examples):
        phishing = sum(example.label == PHISHING for example in examples)
        return {"total": len(examples), "phishing": phishing, "legitimate": len(examples) - phishing}

    return {
        "train": counts(splits.train),
        "validation": counts(splits.validation),
        "test": counts(splits.test),
        "duplicates_dropped": splits.duplicates_dropped,
        "conflicting_urls_dropped": splits.conflicts_dropped,
    }
