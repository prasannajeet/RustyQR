package com.p2.apps.rustyqr.model

import arrow.core.Either

/**
 * Reads a QR code from a camera frame.
 *
 * [com.p2.apps.rustyqr.bridge.QrBridge] is the production implementation. The camera hands every frame it scans to
 * this port, so a different decoder changes the adapter and nothing in the camera code.
 */
fun interface QrDecoder {
    /**
     * Decodes [pixels], an 8-bit luma (grayscale) frame of [width] × [height] pixels packed row by row with no
     * padding. Blocking: call it on the camera's analysis thread, never the main thread.
     *
     * Most frames hold no code, so [Either.Left] is the usual answer and callers drop it.
     *
     * @return [Either.Right] with the [ScanResult], or [Either.Left] with a [QrError].
     */
    fun decodeLuma(
        pixels: ByteArray,
        width: Int,
        height: Int,
    ): Either<QrError, ScanResult>
}
