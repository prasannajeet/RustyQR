"""Metrics and threshold choice, in plain NumPy so they are easy to test and to read."""

import numpy as np


def roc_auc(scores, labels):
    """Area under the ROC curve: the chance a random phishing URL outscores a random legitimate one.

    Computed from ranks (the Mann-Whitney U statistic), with ties counted as half.
    """
    scores = np.asarray(scores, dtype=np.float64)
    labels = np.asarray(labels, dtype=bool)
    positives, negatives = labels.sum(), (~labels).sum()
    if positives == 0 or negatives == 0:
        raise ValueError("ROC AUC needs at least one phishing and one legitimate example")
    order = np.argsort(scores, kind="mergesort")
    ranks = np.empty(len(scores), dtype=np.float64)
    sorted_scores = scores[order]
    start = 0
    while start < len(sorted_scores):  # average the ranks of tied scores
        end = start
        while end + 1 < len(sorted_scores) and sorted_scores[end + 1] == sorted_scores[start]:
            end += 1
        ranks[order[start : end + 1]] = (start + end) / 2 + 1
        start = end + 1
    rank_sum = ranks[labels].sum()
    return float((rank_sum - positives * (positives + 1) / 2) / (positives * negatives))


def threshold_for_fpr(scores, labels, max_fpr):
    """The lowest threshold whose false-positive rate on these examples is at most max_fpr.

    A URL is flagged when its score is >= the threshold, the same rule as rusty_qr_core::risk::assess.
    The threshold is a float32, because that is what the phone compares in. It sits one float32 step
    above the highest legitimate score that must not be flagged, so the comparison in Rust gives the
    same answer as here.
    """
    scores = np.asarray(scores, dtype=np.float32)
    labels = np.asarray(labels, dtype=bool)
    legitimate = np.sort(scores[~labels])[::-1]  # highest first
    if len(legitimate) == 0:
        raise ValueError("choosing a threshold needs at least one legitimate example")
    allowed = int(np.floor(max_fpr * len(legitimate)))
    if allowed >= len(legitimate):
        return float(legitimate.min())
    must_pass = legitimate[allowed]  # the highest score that must stay below the threshold
    threshold = np.nextafter(must_pass, np.float32(np.inf), dtype=np.float32)
    if threshold > 1.0:
        raise ValueError("legitimate URLs score 1.0, so no threshold reaches the false-positive target")
    return float(threshold)


def at_threshold(scores, labels, threshold):
    """Precision, recall and false-positive rate when everything >= threshold is flagged."""
    scores = np.asarray(scores, dtype=np.float32)
    labels = np.asarray(labels, dtype=bool)
    flagged = scores >= np.float32(threshold)
    true_positives = int((flagged & labels).sum())
    false_positives = int((flagged & ~labels).sum())
    false_negatives = int((~flagged & labels).sum())
    negatives = int((~labels).sum())
    return {
        "threshold": float(threshold),
        "precision": true_positives / (true_positives + false_positives) if true_positives + false_positives else 0.0,
        "recall": true_positives / (true_positives + false_negatives) if true_positives + false_negatives else 0.0,
        "false_positive_rate": false_positives / negatives if negatives else 0.0,
        "true_positives": true_positives,
        "false_positives": false_positives,
        "false_negatives": false_negatives,
        "true_negatives": negatives - false_positives,
    }


def threshold_table(scores, labels, thresholds=(0.5, 0.7, 0.8, 0.9, 0.95, 0.99)):
    """The same numbers at a few fixed thresholds, so a different trade-off can be read off directly."""
    return [at_threshold(scores, labels, threshold) for threshold in thresholds]
