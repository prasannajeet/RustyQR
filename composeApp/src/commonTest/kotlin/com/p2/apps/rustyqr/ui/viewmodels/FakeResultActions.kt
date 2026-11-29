package com.p2.apps.rustyqr.ui.viewmodels

import com.p2.apps.rustyqr.model.ResultActions

/** A [ResultActions] that records each request instead of touching the device. */
internal class FakeResultActions : ResultActions {
    var hapticTaps = 0
        private set
    val opened = mutableListOf<String>()

    /** Each copy as (label, text). */
    val copied = mutableListOf<Pair<String, String>>()

    override fun hapticTap() {
        hapticTaps++
    }

    override fun open(url: String) {
        opened += url
    }

    override fun copy(
        label: String,
        text: String,
    ) {
        copied += label to text
    }
}
