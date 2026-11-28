"""Tests for cleaning and splitting. They use made-up rows and need no network."""

import pyarrow as pa
import pyarrow.parquet as pq
import pytest

import quishing_data as data


def example(url, label=0):
    return data.Example(url=url, label=label, domain=data.registered_domain(url))


@pytest.mark.parametrize(
    ("url", "domain"),
    [
        ("https://www.example.com/a", "example.com"),
        ("http://login.example.co.uk/x?y=1", "example.co.uk"),
        ("HTTPS://Sub.Example.COM", "example.com"),
        ("http://192.168.1.10/paypal", "192.168.1.10"),
        ("example.org/path", "example.org"),
        ("http://localhost:8080/", "localhost"),
    ],
)
def test_registered_domain(url, domain):
    assert data.registered_domain(url) == domain


def test_prepare_url_trims_and_cuts_at_the_byte_limit():
    assert data.prepare_url("  https://example.com \n") == "https://example.com"
    at_limit = "a" * data.MAX_URL_BYTES
    assert data.prepare_url(at_limit) == at_limit
    assert data.prepare_url(at_limit + "b") == at_limit


def test_prepare_url_never_splits_a_character():
    # "é" is two bytes; one byte short of the limit, a whole "é" no longer fits.
    url = "a" * (data.MAX_URL_BYTES - 1) + "é"
    assert data.prepare_url(url) == "a" * (data.MAX_URL_BYTES - 1)


def test_clean_drops_duplicates_and_conflicting_labels():
    rows = [
        ("https://a.com", "phishing"),
        ("https://a.com ", "phishing"),  # same URL once trimmed
        ("https://b.com", "legitimate"),
        ("https://c.com", "phishing"),
        ("https://c.com", "legitimate"),  # conflicting labels: both copies go
        ("   ", "legitimate"),  # empty once trimmed
    ]
    examples, duplicates, conflicts = data.clean(rows)
    assert sorted((e.url, data.LABELS[e.label]) for e in examples) == [
        ("https://a.com", "phishing"),
        ("https://b.com", "legitimate"),
    ]
    assert duplicates == 1
    assert conflicts == 1


def test_clean_rejects_unknown_labels():
    with pytest.raises(ValueError, match="unexpected status"):
        data.clean([("https://a.com", "spam")])


def test_no_registered_domain_is_in_two_splits():
    examples = [example(f"https://{sub}.site{n}.com/{path}") for n in range(300) for sub in ("www", "login") for path in ("a", "b")]
    train, validation, test = data.split_by_domain(examples)
    domains = [{e.domain for e in split} for split in (train, validation, test)]
    assert not domains[0] & domains[1]
    assert not domains[0] & domains[2]
    assert not domains[1] & domains[2]
    assert len(train) + len(validation) + len(test) == len(examples)


def test_split_shares_are_roughly_seventy_fifteen_fifteen():
    examples = [example(f"https://site{n}.com") for n in range(4000)]
    train, validation, test = data.split_by_domain(examples)
    assert 0.66 < len(train) / len(examples) < 0.74
    assert 0.12 < len(validation) / len(examples) < 0.18
    assert 0.12 < len(test) / len(examples) < 0.18


def test_split_is_the_same_every_run_and_in_any_input_order():
    examples = [example(f"https://site{n}.com/{n}") for n in range(500)]
    first = data.split_by_domain(examples)
    second = data.split_by_domain(list(reversed(examples)))
    assert first == second


def test_smoke_sample_is_about_one_percent():
    examples = [example(f"https://site{n}.com") for n in range(20000)]
    sample = data.smoke_sample(examples)
    assert 100 < len(sample) < 300


def test_load_splits_reads_local_parquet(tmp_path):
    for name in ("train.parquet", "test.parquet"):
        table = pa.table(
            {
                "url": [f"https://{name}-{n}.com" for n in range(50)],
                "length_url": list(range(50)),  # one of the 87 feature columns, which are ignored
                "status": ["phishing" if n % 2 else "legitimate" for n in range(50)],
            }
        )
        pq.write_table(table, tmp_path / name)
    splits = data.load_splits(data_dir=tmp_path)
    summary = data.describe(splits)
    assert summary["train"]["total"] + summary["validation"]["total"] + summary["test"]["total"] == 100
    assert summary["duplicates_dropped"] == 0


def test_local_dataset_names_missing_files(tmp_path):
    with pytest.raises(FileNotFoundError, match="train.parquet"):
        data.local_dataset(tmp_path)
