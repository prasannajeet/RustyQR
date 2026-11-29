package com.p2.apps.rustyqr.model

/**
 * What the Scan screen asks the device to do with a result: a haptic tap when a code is read, then opening or copying
 * its content.
 *
 * [com.p2.apps.rustyqr.bridge.PlatformResultActions] is the production implementation. The seam lets ViewModel tests
 * check each action without touching the device. Call every function on the main thread.
 */
interface ResultActions {
    /** A short haptic tap, confirming that a code was read. */
    fun hapticTap()

    /** Opens [url] in the platform's default handler. [url] starts with `http://` or `https://`. */
    fun open(url: String)

    /**
     * Puts [text] on the clipboard as plain text. [label] describes the clip to the user, on platforms that show
     * one.
     */
    fun copy(
        label: String,
        text: String,
    )
}
