"""Tests for the metrics and the threshold rule."""

import numpy as np
import pytest

import metrics


def test_roc_auc_perfect_and_reversed():
    assert metrics.roc_auc([0.9, 0.8, 0.2, 0.1], [1, 1, 0, 0]) == 1.0
    assert metrics.roc_auc([0.1, 0.2, 0.8, 0.9], [1, 1, 0, 0]) == 0.0


def test_roc_auc_counts_ties_as_half():
    assert metrics.roc_auc([0.5, 0.5], [1, 0]) == 0.5
    # One phishing URL outscores one legitimate URL and ties the other: (1 + 0.5) / 2.
    assert metrics.roc_auc([0.7, 0.7, 0.3], [1, 0, 0]) == 0.75


def test_roc_auc_needs_both_classes():
    with pytest.raises(ValueError):
        metrics.roc_auc([0.1, 0.2], [0, 0])


def test_threshold_keeps_false_positives_within_the_limit():
    rng = np.random.default_rng(7)
    legitimate = rng.uniform(0.0, 0.6, 1000).astype(np.float32)
    phishing = rng.uniform(0.4, 1.0, 1000).astype(np.float32)
    scores = np.concatenate([legitimate, phishing])
    labels = np.array([0] * 1000 + [1] * 1000)
    threshold = metrics.threshold_for_fpr(scores, labels, 0.02)
    result = metrics.at_threshold(scores, labels, threshold)
    assert result["false_positives"] == 20  # exactly the 2% allowed, no ties in uniform floats
    assert result["false_positive_rate"] <= 0.02


def test_threshold_is_the_lowest_that_meets_the_limit():
    scores = np.array([0.1, 0.2, 0.3, 0.4, 0.9], dtype=np.float32)
    labels = np.array([0, 0, 0, 0, 1])
    threshold = metrics.threshold_for_fpr(scores, labels, 0.0)
    assert threshold > 0.4
    assert np.float32(threshold) == np.nextafter(np.float32(0.4), np.float32(1.0))
    # One float32 step lower and the highest legitimate URL is flagged.
    lower = np.nextafter(np.float32(threshold), np.float32(0.0))
    assert metrics.at_threshold(scores, labels, lower)["false_positives"] == 1


def test_threshold_with_ties_stays_within_the_limit():
    scores = np.array([0.5] * 10 + [0.9], dtype=np.float32)
    labels = np.array([0] * 10 + [1])
    threshold = metrics.threshold_for_fpr(scores, labels, 0.15)  # one may be flagged, but all ten tie
    assert metrics.at_threshold(scores, labels, threshold)["false_positives"] == 0


def test_threshold_cannot_go_above_one():
    with pytest.raises(ValueError, match="score 1.0"):
        metrics.threshold_for_fpr(np.array([1.0, 1.0], dtype=np.float32), np.array([0, 0]), 0.0)


def test_at_threshold_counts_a_score_equal_to_the_threshold_as_flagged():
    result = metrics.at_threshold([0.8, 0.8], [1, 0], 0.8)
    assert result["true_positives"] == 1
    assert result["false_positives"] == 1
