package com.p2.apps.rustyqr.ui.viewmodels

import com.p2.apps.rustyqr.model.CameraFailure
import com.p2.apps.rustyqr.model.CameraPermissions
import com.p2.apps.rustyqr.model.ScanResult
import com.p2.apps.rustyqr.ui.mvi.ScanScreenIntent
import com.p2.apps.rustyqr.ui.mvi.ScanScreenState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

@OptIn(ExperimentalCoroutinesApi::class)
class ScanViewModelTest {
    /** A [CameraPermissions] whose answers the test sets and which records what the ViewModel asked of it. */
    private class FakePermissions : CameraPermissions {
        var granted = false
        var permanentlyDenied = false
        var settingsOpened = 0
        val pendingRequests = mutableListOf<(Boolean) -> Unit>()

        override fun isGranted() = granted

        override fun isPermanentlyDenied() = permanentlyDenied

        override fun request(onResult: (Boolean) -> Unit) {
            pendingRequests += onResult
        }

        override fun openSettings() {
            settingsOpened++
        }
    }

    /**
     * Start Scanning also loads the URL risk model in a coroutine. Nothing here advances the dispatcher, so that load
     * stays queued; ScanViewModelRiskTest covers it.
     */
    private val dispatcher = StandardTestDispatcher()
    private val permissions = FakePermissions()
    private val viewModel =
        ScanViewModel(
            permissions,
            riskChecker = FakeUrlRiskChecker(),
            riskDispatcher = dispatcher,
            actions = FakeResultActions(),
        )

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(dispatcher)
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private fun startCamera() {
        // The state a granted permission produces, reached directly instead of through StartScanning.
        viewModel.onIntent(ScanScreenIntent.PermissionResult(granted = true))
    }

    private fun assertDismissed() {
        val state = viewModel.state.value
        assertFalse(state.isSheetVisible)
        assertNull(state.sheetContent)
        assertFalse(state.isCameraActive)
        assertFalse(state.isScanning)
        assertFalse(state.isCameraWarmingUp)
    }

    @Test
    fun cameraFailedClearsWarmUpAndRecordsTheFailure() {
        startCamera()
        assertEquals(true, viewModel.state.value.isCameraWarmingUp)

        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.NoCamera))

        val state = viewModel.state.value
        assertEquals(CameraFailure.NoCamera, state.cameraFailure)
        assertFalse(state.isCameraWarmingUp)
        assertFalse(state.isCameraActive)
        assertFalse(state.isScanning)
    }

    @Test
    fun cameraFailedKeepsPermissionSoTheErrorIsNotShownAsDenied() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.CouldNotStart))
        assertEquals(true, viewModel.state.value.hasPermission)
        assertEquals(CameraFailure.CouldNotStart, viewModel.state.value.cameraFailure)
    }

    @Test
    fun retryClearsTheFailureAndStartsTheCameraAgain() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.CouldNotStart))

        viewModel.onIntent(ScanScreenIntent.RetryCamera)

        val state = viewModel.state.value
        assertNull(state.cameraFailure)
        assertTrue(state.isCameraActive)
        assertTrue(state.isCameraWarmingUp)
        assertTrue(state.isScanning)
    }

    @Test
    fun retryIsIgnoredWhenThereIsNoCamera() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.NoCamera))
        val failed = viewModel.state.value

        viewModel.onIntent(ScanScreenIntent.RetryCamera)

        assertEquals(failed, viewModel.state.value)
    }

    @Test
    fun retryWithoutAFailureDoesNothing() {
        val before = viewModel.state.value
        viewModel.onIntent(ScanScreenIntent.RetryCamera)
        assertEquals(before, viewModel.state.value)
    }

    @Test
    fun cameraReadyClearsTheWarmUpAndKeepsTheCameraRunning() {
        startCamera()

        viewModel.onIntent(ScanScreenIntent.CameraReady)

        val state = viewModel.state.value
        assertFalse(state.isCameraWarmingUp)
        assertTrue(state.isCameraActive)
        assertTrue(state.isScanning)
    }

    @Test
    fun secondFrameDecodedIsIgnoredAndTheFirstResultWins() {
        startCamera()

        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("first")))
        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("second")))

        val state = viewModel.state.value
        assertEquals(ScanResult("first"), state.sheetContent)
        assertTrue(state.isSheetVisible)
    }

    @Test
    fun decodeOpensTheSheetAndStopsScanning() {
        startCamera()

        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("a")))

        assertTrue(viewModel.state.value.isSheetVisible)
        assertFalse(viewModel.state.value.isScanning)
    }

    @Test
    fun dismissSheetStopsTheCameraAndHidesTheSheet() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("a")))

        viewModel.onIntent(ScanScreenIntent.DismissSheet)

        assertDismissed()
    }

    @Test
    fun decodeAfterDismissIsAccepted() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("first")))
        viewModel.onIntent(ScanScreenIntent.DismissSheet)
        startCamera()

        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("second")))

        val state = viewModel.state.value
        assertEquals(ScanResult("second"), state.sheetContent)
        assertTrue(state.isSheetVisible)
    }

    @Test
    fun resumeWithPermissionGrantedInSettingsStartsTheCamera() {
        permissions.permanentlyDenied = true
        viewModel.onIntent(ScanScreenIntent.PermissionResult(granted = false))
        assertTrue(viewModel.state.value.isPermanentlyDenied)
        permissions.permanentlyDenied = false
        permissions.granted = true

        viewModel.onIntent(ScanScreenIntent.ScreenResumed)

        val state = viewModel.state.value
        assertTrue(state.hasPermission)
        assertFalse(state.isPermanentlyDenied)
        assertTrue(state.isCameraActive)
        assertTrue(state.isScanning)
        assertTrue(state.isCameraWarmingUp)
    }

    @Test
    fun resumeWhilePermissionIsStillDeniedKeepsTheDeniedScreen() {
        viewModel.onIntent(ScanScreenIntent.PermissionResult(granted = false))
        val denied = viewModel.state.value

        viewModel.onIntent(ScanScreenIntent.ScreenResumed)

        assertEquals(denied, viewModel.state.value)
    }

    @Test
    fun resumeBeforePermissionWasEverRequestedDoesNotStartTheCamera() {
        permissions.granted = true

        viewModel.onIntent(ScanScreenIntent.ScreenResumed)

        assertEquals(ScanScreenState(), viewModel.state.value)
    }

    @Test
    fun resumeWithPermissionAlreadyGrantedLeavesARunningCameraAlone() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.CameraReady)
        permissions.granted = true
        val running = viewModel.state.value

        viewModel.onIntent(ScanScreenIntent.ScreenResumed)

        assertEquals(running, viewModel.state.value)
    }

    @Test
    fun previewStartedShowsTheWarmUpLoaderAgainAfterTheCameraWasReady() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.CameraReady)
        assertFalse(viewModel.state.value.isCameraWarmingUp)

        viewModel.onIntent(ScanScreenIntent.PreviewStarted)

        assertTrue(viewModel.state.value.isCameraWarmingUp)
    }

    @Test
    fun previewStartedWithTheCameraOffDoesNotShowTheLoader() {
        viewModel.onIntent(ScanScreenIntent.PreviewStarted)
        assertFalse(viewModel.state.value.isCameraWarmingUp)

        startCamera()
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.CouldNotStart))
        viewModel.onIntent(ScanScreenIntent.PreviewStarted)
        assertFalse(viewModel.state.value.isCameraWarmingUp)
    }

    @Test
    fun failureWhileTheSheetShowsKeepsTheSheetUntilItIsDismissed() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("a")))

        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.CouldNotStart))
        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("b")))
        assertEquals(ScanResult("a"), viewModel.state.value.sheetContent)

        viewModel.onIntent(ScanScreenIntent.DismissSheet)
        assertFalse(viewModel.state.value.isSheetVisible)
    }

    @Test
    fun failureWithNoSheetThenRetryStillOpensTheSheetOnTheNextDecode() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.CouldNotStart))
        viewModel.onIntent(ScanScreenIntent.RetryCamera)

        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("a")))

        val state = viewModel.state.value
        assertTrue(state.isSheetVisible)
        assertEquals(ScanResult("a"), state.sheetContent)
    }

    @Test
    fun resumeWhileBlockedWithTheResultSheetOpenDoesNotScan() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("first")))
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.BlockedByDevice))

        viewModel.onIntent(ScanScreenIntent.ScreenResumed)
        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("second")))

        val state = viewModel.state.value
        assertFalse(state.isScanning)
        assertNull(state.cameraFailure)
        assertTrue(state.isSheetVisible)
        assertEquals(ScanResult("first"), state.sheetContent)
    }

    @Test
    fun retryWithTheResultSheetOpenDoesNotScan() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("first")))
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.CouldNotStart))

        viewModel.onIntent(ScanScreenIntent.RetryCamera)
        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("second")))

        assertFalse(viewModel.state.value.isScanning)
        assertEquals(ScanResult("first"), viewModel.state.value.sheetContent)
    }

    @Test
    fun failureWhileResultSheetIsVisibleSurvivesDismissingTheSheet() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.FrameDecoded(ScanResult("a")))
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.CouldNotStart))

        viewModel.onIntent(ScanScreenIntent.DismissSheet)

        val state = viewModel.state.value
        assertEquals(CameraFailure.CouldNotStart, state.cameraFailure)
        assertFalse(state.isSheetVisible)
    }

    @Test
    fun resumeWhileBlockedByDeviceClearsTheFailureAndRestartsTheCamera() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.BlockedByDevice))
        assertEquals(CameraFailure.BlockedByDevice, viewModel.state.value.cameraFailure)

        viewModel.onIntent(ScanScreenIntent.ScreenResumed)

        val state = viewModel.state.value
        assertNull(state.cameraFailure)
        assertTrue(state.isCameraActive)
        assertTrue(state.isScanning)
        assertTrue(state.isCameraWarmingUp)
    }

    @Test
    fun resumeWhileNotBlockedKeepsOtherFailures() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.NoCamera))
        val failed = viewModel.state.value

        viewModel.onIntent(ScanScreenIntent.ScreenResumed)

        assertEquals(failed, viewModel.state.value)
    }

    @Test
    fun resumeWhileCouldNotStartKeepsTheFailureAndWaitsForTryAgain() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.CouldNotStart))
        val failed = viewModel.state.value

        viewModel.onIntent(ScanScreenIntent.ScreenResumed)

        assertEquals(failed, viewModel.state.value)
    }

    @Test
    fun blockedByDeviceCannotBeRetriedWithTheRetryIntent() {
        startCamera()
        viewModel.onIntent(ScanScreenIntent.CameraFailed(CameraFailure.BlockedByDevice))
        val blocked = viewModel.state.value

        viewModel.onIntent(ScanScreenIntent.RetryCamera)

        assertEquals(blocked, viewModel.state.value)
    }

    @Test
    fun startScanningWithPermissionStartsTheCameraWithoutAsking() {
        permissions.granted = true

        viewModel.onIntent(ScanScreenIntent.StartScanning)

        val state = viewModel.state.value
        assertTrue(state.hasPermission)
        assertTrue(state.permissionRequested)
        assertFalse(state.isPermanentlyDenied)
        assertTrue(state.isCameraActive)
        assertTrue(permissions.pendingRequests.isEmpty())
    }

    @Test
    fun startScanningWithoutPermissionAsksAndAppliesTheAnswer() {
        permissions.permanentlyDenied = true

        viewModel.onIntent(ScanScreenIntent.StartScanning)
        assertEquals(1, permissions.pendingRequests.size)
        assertFalse(viewModel.state.value.permissionRequested)
        permissions.pendingRequests.single()(false)

        val state = viewModel.state.value
        assertFalse(state.hasPermission)
        assertTrue(state.permissionRequested)
        assertTrue(state.isPermanentlyDenied)
        assertFalse(state.isCameraActive)
    }

    @Test
    fun grantingThePermissionFromTheDialogStartsTheCamera() {
        viewModel.onIntent(ScanScreenIntent.RequestPermission)
        permissions.pendingRequests.single()(true)

        assertTrue(viewModel.state.value.isCameraActive)
    }

    @Test
    fun resumeAfterGrantingInSettingsClearsThePermanentlyDeniedFlag() {
        permissions.permanentlyDenied = true
        viewModel.onIntent(ScanScreenIntent.PermissionResult(granted = false))
        assertTrue(viewModel.state.value.isPermanentlyDenied)
        permissions.granted = true

        viewModel.onIntent(ScanScreenIntent.ScreenResumed)

        assertFalse(viewModel.state.value.isPermanentlyDenied)
        assertTrue(viewModel.state.value.hasPermission)
    }

    @Test
    fun openSettingsIsForwardedToThePlatform() {
        viewModel.onIntent(ScanScreenIntent.OpenSettings)

        assertEquals(1, permissions.settingsOpened)
    }

    @Test
    fun initialStateHasNoFailure() {
        assertEquals(ScanScreenState(), viewModel.state.value)
    }
}
