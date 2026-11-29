package com.p2.apps.rustyqr.ui.mvi

import com.p2.apps.rustyqr.model.CameraFailure
import com.p2.apps.rustyqr.model.ScanResult

/**
 * User intents for the Scan screen.
 */
sealed interface ScanQRCodeScreenIntent {
    /** A camera frame decoded. The first decode opens the result sheet; later ones are ignored while it is open. */
    data class FrameDecoded(
        val result: ScanResult,
    ) : ScanQRCodeScreenIntent

    /** User closed the result sheet: swiped it away, tapped "Scan Again", or copied the result. */
    data object DismissSheet : ScanQRCodeScreenIntent

    /** User tapped Open on a URL result. The ViewModel opens the result the sheet shows, and only if it is a URL. */
    data object OpenContent : ScanQRCodeScreenIntent

    /**
     * User tapped Copy. The ViewModel copies the result the sheet shows. [label] is the clip's description, already
     * resolved from resources.
     */
    data class CopyContent(
        val label: String,
    ) : ScanQRCodeScreenIntent

    /** Permission check result received. */
    data class PermissionResult(
        val granted: Boolean,
    ) : ScanQRCodeScreenIntent

    /** User tapped "Grant Permission". */
    data object RequestPermission : ScanQRCodeScreenIntent

    /** User tapped "Open Settings" (permission permanently denied). */
    data object OpenSettings : ScanQRCodeScreenIntent

    /** User tapped "Start Scanning" on the idle screen — lazily checks permission and activates camera. */
    data object StartScanning : ScanQRCodeScreenIntent

    /** The camera is unusable: none on the device, or it failed to start or died mid-session. Shows the error. */
    data class CameraFailed(
        val failure: CameraFailure,
    ) : ScanQRCodeScreenIntent

    /** User tapped "Try Again" on a retryable camera error — clears it and starts the camera again. */
    data object RetryCamera : ScanQRCodeScreenIntent

    /** First camera frame has been delivered — clears the warm-up loader overlay. */
    data object CameraReady : ScanQRCodeScreenIntent

    /** A camera preview session began: show the warm-up loader again until it delivers its first frame. */
    data object PreviewStarted : ScanQRCodeScreenIntent

    /**
     * The Scan screen resumed. Sent when the host lifecycle resumes (returning to the app, rotation) and when the
     * screen enters composition (switching back to the Scan tab). The ViewModel re-checks a denied permission and
     * restarts a camera the device had blocked.
     */
    data object ScreenResumed : ScanQRCodeScreenIntent
}
