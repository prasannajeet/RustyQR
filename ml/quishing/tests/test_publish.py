"""Tests for publish.py. The Hub upload is replaced by a fake; nothing here needs a token or network."""

import json

import pytest

import publish


def write_run(out, smoke=False, within_target=True, baseline=True):
    model_dir = out / "model"
    model_dir.mkdir(parents=True)
    for name in publish.APP_FILES:
        (model_dir / name).write_bytes(name.encode())
    result = {
        "threshold": 0.912345,
        "test": {"precision": 0.95, "recall": 0.8, "false_positive_rate": 0.018 if within_target else 0.05},
        "test_roc_auc": 0.97,
    }
    report = {
        "max_false_positive_rate": 0.02,
        "smoke": smoke,
        "dataset": {
            "splits": {
                "train": {"total": 7000},
                "validation": {"total": 1500},
                "test": {"total": 1600},
                "duplicates_dropped": 3,
                "conflicting_urls_dropped": 1,
            }
        },
        "model": result,
        "baseline": dict(result, threshold=0.5) if baseline else None,
        "test_fpr_within_target": within_target,
    }
    (out / "eval.json").write_text(json.dumps(report))
    training = {
        "epochs": 4,
        "learning_rate": 1e-4,
        "batch_size": 32,
        "seed": 1,
        "device": "mps",
        "versions": {"torch": "2.15.0", "transformers": "5.24.1"},
    }
    (model_dir / "training.json").write_text(json.dumps(training))
    return model_dir


@pytest.fixture
def no_upload(monkeypatch):
    calls = []

    def fake_upload(model_dir, repo_id, private, token):
        calls.append((repo_id, private, token))
        return "abc123"

    monkeypatch.setattr(publish, "upload", fake_upload)
    return calls


def test_dry_run_writes_the_card_and_uploads_nothing(tmp_path, no_upload, monkeypatch):
    monkeypatch.delenv("HF_TOKEN", raising=False)
    model_dir = write_run(tmp_path)
    lock = tmp_path / "model.lock.json"
    assert publish.main(["--repo-id", "me/risk", "--out", str(tmp_path), "--lock", str(lock), "--dry-run"]) == 0
    card = (model_dir / "README.md").read_text()
    assert "0.912345" in card
    assert "| 95.0% | 80.0% | 1.8% | 0.9700 |" in card
    assert "CC-BY-4.0" in card and "Hannousse" in card
    assert not no_upload
    assert not lock.exists()


def test_publish_needs_the_token_from_the_environment(tmp_path, no_upload, monkeypatch, capsys):
    monkeypatch.delenv("HF_TOKEN", raising=False)
    write_run(tmp_path)
    assert publish.main(["--repo-id", "me/risk", "--out", str(tmp_path), "--lock", str(tmp_path / "l.json")]) == 2
    assert "HF_TOKEN is not set" in capsys.readouterr().err
    assert not no_upload


def test_publish_writes_the_lock_with_commit_threshold_and_hashes(tmp_path, no_upload, monkeypatch):
    monkeypatch.setenv("HF_TOKEN", "hf_test")
    model_dir = write_run(tmp_path)
    lock_path = tmp_path / "model.lock.json"
    assert publish.main(["--repo-id", "me/risk", "--out", str(tmp_path), "--lock", str(lock_path)]) == 0
    assert no_upload == [("me/risk", False, "hf_test")]
    lock = json.loads(lock_path.read_text())
    assert lock["repo_id"] == "me/risk"
    assert lock["revision"] == "abc123"
    assert lock["threshold"] == 0.912345
    assert set(lock["files"]) == set(publish.APP_FILES)
    expected = publish.data.sha256_of(model_dir / "config.json")
    assert lock["files"]["config.json"] == {"sha256": expected, "size": len(b"config.json")}


def test_publish_refuses_a_smoke_run(tmp_path, no_upload, monkeypatch, capsys):
    monkeypatch.setenv("HF_TOKEN", "hf_test")
    write_run(tmp_path, smoke=True)
    assert publish.main(["--repo-id", "me/risk", "--out", str(tmp_path), "--lock", str(tmp_path / "l.json")]) == 1
    assert "--smoke" in capsys.readouterr().err
    assert not no_upload


def test_publish_refuses_too_many_false_positives_unless_forced(tmp_path, no_upload, monkeypatch):
    monkeypatch.setenv("HF_TOKEN", "hf_test")
    write_run(tmp_path, within_target=False, baseline=False)
    args = ["--repo-id", "me/risk", "--out", str(tmp_path), "--lock", str(tmp_path / "l.json")]
    assert publish.main(args) == 1
    assert publish.main([*args, "--force"]) == 0
    assert len(no_upload) == 1


def test_repo_id_must_name_an_owner(tmp_path, no_upload):
    write_run(tmp_path)
    assert publish.main(["--repo-id", "risk", "--out", str(tmp_path), "--dry-run"]) == 2
