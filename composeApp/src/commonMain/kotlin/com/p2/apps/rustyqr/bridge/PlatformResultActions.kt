package com.p2.apps.rustyqr.bridge

import com.p2.apps.rustyqr.model.ResultActions

/** [ResultActions] backed by the platform bridge. */
internal object PlatformResultActions : ResultActions {
    override fun hapticTap() = triggerHaptic()

    override fun open(url: String) = openUrl(url)

    override fun copy(
        label: String,
        text: String,
    ) = copyPlainText(label, text)
}
