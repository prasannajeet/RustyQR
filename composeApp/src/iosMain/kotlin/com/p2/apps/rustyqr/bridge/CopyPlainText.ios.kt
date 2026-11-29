package com.p2.apps.rustyqr.bridge

import platform.UIKit.UIPasteboard

/** The iOS pasteboard has no clip label, so [label] is ignored. */
actual fun copyPlainText(
    label: String,
    text: String,
) {
    UIPasteboard.generalPasteboard.string = text
}
