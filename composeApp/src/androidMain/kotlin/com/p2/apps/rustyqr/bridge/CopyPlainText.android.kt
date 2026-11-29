package com.p2.apps.rustyqr.bridge

import android.content.ClipData
import android.content.ClipboardManager
import com.p2.apps.rustyqr.AppContextHolder

actual fun copyPlainText(
    label: String,
    text: String,
) {
    AppContextHolder.context
        .getSystemService(ClipboardManager::class.java)
        ?.setPrimaryClip(ClipData.newPlainText(label, text))
}
