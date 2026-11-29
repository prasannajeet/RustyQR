package com.p2.apps.rustyqr.ui.viewmodels

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.p2.apps.rustyqr.bridge.PlatformCameraPermissions
import com.p2.apps.rustyqr.bridge.PlatformResultActions
import com.p2.apps.rustyqr.bridge.logInfo
import com.p2.apps.rustyqr.bridge.sharedUrlRiskChecker
import com.p2.apps.rustyqr.model.CameraFailure
import com.p2.apps.rustyqr.model.CameraPermissions
import com.p2.apps.rustyqr.model.QrContentType
import com.p2.apps.rustyqr.model.ResultActions
import com.p2.apps.rustyqr.model.UrlRiskChecker
import com.p2.apps.rustyqr.model.detectContentType
import com.p2.apps.rustyqr.ui.mvi.ScanQRCodeScreenIntent
import com.p2.apps.rustyqr.ui.mvi.ScanScreenState
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val LOG_TAG = "Scan"

/**
 * Processes [ScanQRCodeScreenIntent]s and manages [ScanScreenState].
 *
 * All permission queries and requests go through [permissions], and the haptic tap, Open and Copy go through
 * [actions]; tests substitute both.
 *
 * State mutations always happen on the main thread via [kotlinx.coroutines.Dispatchers.Main].
 *
 * First decode wins: while the result sheet is visible, further [ScanQRCodeScreenIntent.FrameDecoded] intents are
 * ignored. The sheet opens on the first decode and closes on [ScanQRCodeScreenIntent.DismissSheet]. A camera failure leaves the sheet alone, and a restarted camera does not
 * scan under an open sheet.
 *
 * URL risk check: Start Scanning loads the model through [riskChecker], so the first scan doesn't wait for it. A
 * decoded URL opens the sheet at once and is scored on [riskDispatcher]; the verdict joins the sheet only if that
 * sheet is still open. Plain text is never scored. A failed load or score goes to [log] and the sheet stays as it
 * would be without the check.
 */
class ScanViewModel(
    private val permissions: CameraPermissions = PlatformCameraPermissions,
    private val riskChecker: UrlRiskChecker = sharedUrlRiskChecker,
    private val riskDispatcher: CoroutineDispatcher = Dispatchers.Default,
    private val log: (String) -> Unit = { logInfo(LOG_TAG, it) },
    private val actions: ResultActions = PlatformResultActions,
) : ViewModel() {
    val state: StateFlow<ScanScreenState>
        field = MutableStateFlow(ScanScreenState())

    fun onIntent(intent: ScanQRCodeScreenIntent) {
        when (intent) {
            is ScanQRCodeScreenIntent.FrameDecoded -> handleFrameDecoded(intent)
            is ScanQRCodeScreenIntent.DismissSheet -> handleDismissSheet()
            is ScanQRCodeScreenIntent.OpenContent -> actions.openShownUrl(state.value)
            is ScanQRCodeScreenIntent.CopyContent -> actions.copyShownResult(state.value, intent.label)
            is ScanQRCodeScreenIntent.PermissionResult -> handlePermissionResult(intent.granted)
            is ScanQRCodeScreenIntent.RequestPermission -> handleRequestPermission()
            is ScanQRCodeScreenIntent.OpenSettings -> permissions.openSettings()
            is ScanQRCodeScreenIntent.StartScanning -> handleStartScanning()
            is ScanQRCodeScreenIntent.CameraReady -> handleCameraReady()
            is ScanQRCodeScreenIntent.PreviewStarted -> handlePreviewStarted()
            is ScanQRCodeScreenIntent.ScreenResumed -> handleScreenResumed()
            is ScanQRCodeScreenIntent.CameraFailed -> handleCameraFailed(intent.failure)
            is ScanQRCodeScreenIntent.RetryCamera -> handleRetryCamera()
        }
    }

    private fun handleCameraReady() {
        state.update { it.copy(isCameraWarmingUp = false) }
    }

    /**
     * A new preview session began, for example when the user returns to Scan with the camera still active. The
     * session has not delivered a frame yet, so the warm-up loader covers the black preview until it does.
     */
    private fun handlePreviewStarted() {
        if (state.value.isCameraActive) {
            state.update { it.copy(isCameraWarmingUp = true) }
        }
    }

    /**
     * The Scan screen resumed: the app returned to the foreground, or the tab re-entered composition. Two screens
     * wait for the user to change something outside the app, and neither gets a callback when they do:
     * - A camera the device blocked: clear the failure and start the camera again. If the device still blocks
     *   it, CameraX reports the failure again.
     * - The permission-denied screen: the user may have granted the permission in Settings, so ask the system again.
     */
    private fun handleScreenResumed() {
        val current = state.value
        when {
            current.cameraFailure == CameraFailure.BlockedByDevice -> {
                state.update { it.copy(cameraFailure = null).withCameraActive(true) }
            }

            current.permissionRequested && !current.hasPermission && permissions.isGranted() -> {
                handlePermissionResult(granted = true)
            }
        }
    }

    private fun handleCameraFailed(failure: CameraFailure) {
        // Dropping isCameraActive removes the preview from composition, which releases the camera. The result sheet is
        // left alone; dismissing it is what closes it.
        state.update {
            it.copy(
                isScanning = false,
                isCameraActive = false,
                isCameraWarmingUp = false,
                cameraFailure = failure,
            )
        }
    }

    /**
     * One tap retries: clears the failure and starts the camera again. The preview already left composition, so it
     * comes back with a fresh dispatcher and session. Ignored for failures retrying cannot fix (no camera). Permission
     * was granted when the camera first started; if it was revoked since, the new session reports a failure again.
     */
    private fun handleRetryCamera() {
        if (state.value.cameraFailure?.isRetryable != true) return
        state.update { it.copy(cameraFailure = null).withCameraActive(true) }
    }

    private fun handleFrameDecoded(intent: ScanQRCodeScreenIntent.FrameDecoded) {
        // First decode wins: later decodes are ignored while the sheet is open.
        if (state.value.isSheetVisible) return

        actions.hapticTap()
        val result = intent.result
        state.update {
            it.copy(
                isScanning = false,
                sheetContent = result,
                isSheetVisible = true,
            )
        }

        // The sheet is open already. A URL is scored off the main thread, and the verdict joins the sheet only if it
        // still shows this result (a closed sheet has no content), so a slow verdict never lands on a later scan.
        if (detectContentType(result.content) == QrContentType.URL) {
            viewModelScope.launch {
                withContext(riskDispatcher) { riskChecker.assess(result.content) }.fold(
                    ifLeft = { log("URL risk check failed: ${it.reason}") },
                    ifRight = { verdict ->
                        state.update { if (it.sheetContent == result) it.copy(urlRisk = verdict) else it }
                    },
                )
            }
        }
    }

    private fun handleDismissSheet() {
        state.update {
            it.copy(
                isScanning = false,
                isCameraActive = false,
                isCameraWarmingUp = false,
                sheetContent = null,
                isSheetVisible = false,
                urlRisk = null,
            )
        }
    }

    private fun handlePermissionResult(granted: Boolean) {
        val permanentlyDenied = if (!granted) permissions.isPermanentlyDenied() else false
        state.update {
            it
                .copy(
                    hasPermission = granted,
                    permissionRequested = true,
                    isPermanentlyDenied = permanentlyDenied,
                ).withCameraActive(granted)
        }
    }

    private fun handleRequestPermission() {
        permissions.request { granted ->
            onIntent(ScanQRCodeScreenIntent.PermissionResult(granted))
        }
    }

    private fun handleStartScanning() {
        // Load the risk model while the camera starts, so the first URL scan doesn't wait for it. The checker keeps
        // the loaded model (or the failure), so tapping again costs nothing.
        viewModelScope.launch {
            withContext(riskDispatcher) { riskChecker.load() }
                .onLeft { log("URL risk check unavailable: ${it.reason}") }
        }
        if (permissions.isGranted()) {
            state.update {
                it
                    .copy(
                        hasPermission = true,
                        permissionRequested = true,
                        isPermanentlyDenied = false,
                    ).withCameraActive(true)
            }
        } else {
            permissions.request { granted ->
                onIntent(ScanQRCodeScreenIntent.PermissionResult(granted))
            }
        }
    }
}

/** Opens the URL the result sheet shows. Does nothing when the sheet is closed or shows anything but a URL. */
private fun ResultActions.openShownUrl(state: ScanScreenState) {
    val content = state.sheetContent?.content ?: return
    if (detectContentType(content) == QrContentType.URL) open(content)
}

/** Copies the result the sheet shows, labelled [label]. Does nothing when the sheet is closed. */
private fun ResultActions.copyShownResult(
    state: ScanScreenState,
    label: String,
) {
    val content = state.sheetContent?.content ?: return
    copy(label, content)
}

/**
 * The camera on with the warm-up loader showing, or off. It scans only while no result sheet is open, so a restart
 * (retry, resume, permission result) never replaces a result the user is looking at.
 */
private fun ScanScreenState.withCameraActive(active: Boolean): ScanScreenState =
    copy(isCameraActive = active, isScanning = active && !isSheetVisible, isCameraWarmingUp = active)
