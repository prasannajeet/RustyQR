package com.p2.apps.rustyqr.bridge

/**
 * Puts [text] on the system clipboard as plain text. Main thread only.
 *
 * [label] is a user-visible description of the clip; resolve it from resources before calling. Android stores it
 * with the clip. The iOS pasteboard has no label, so iOS ignores it.
 */
expect fun copyPlainText(
    label: String,
    text: String,
)
