package com.p2.apps.rustyqr.ui.viewmodels

import arrow.core.left
import arrow.core.right
import com.p2.apps.rustyqr.model.CameraPermissions
import com.p2.apps.rustyqr.model.RiskCheckError
import com.p2.apps.rustyqr.model.RiskVerdict
import com.p2.apps.rustyqr.model.ScanResult
import com.p2.apps.rustyqr.ui.mvi.ScanQRCodeScreenIntent
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import kotlin.coroutines.ContinuationInterceptor
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

private const val PHISHING_URL = "http://paypa1-login.example.xyz/verify"
private const val OTHER_URL = "https://kotlinlang.org"
private val suspicious = RiskVerdict.Suspicious(score = 0.97f)

@OptIn(ExperimentalCoroutinesApi::class)
class ScanViewModelRiskTest {
    private val main: TestDispatcher = StandardTestDispatcher()

    /** A separate dispatcher on the same clock, so a test can tell whether risk work left the main dispatcher. */
    private val risk: TestDispatcher = StandardTestDispatcher(main.scheduler, name = "risk")
    private val logged = mutableListOf<String>()

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(main)
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private object GrantedPermissions : CameraPermissions {
        override fun isGranted() = true

        override fun isPermanentlyDenied() = false

        override fun request(onResult: (Boolean) -> Unit) = onResult(true)

        override fun openSettings() = Unit
    }

    private fun viewModel(checker: FakeUrlRiskChecker) =
        ScanViewModel(
            GrantedPermissions,
            riskChecker = checker,
            riskDispatcher = risk,
            log = { logged += it },
            actions = FakeResultActions(),
        )

    private fun ScanViewModel.scan(content: String) = onIntent(ScanQRCodeScreenIntent.FrameDecoded(ScanResult(content)))

    @Test
    fun sheetOpensBeforeTheVerdictThenShowsIt() =
        runTest(main) {
            val viewModel = viewModel(FakeUrlRiskChecker(verdictFor = { suspicious.right() }))

            viewModel.scan(PHISHING_URL)
            assertTrue(viewModel.state.value.isSheetVisible)
            assertNull(viewModel.state.value.urlRisk)

            advanceUntilIdle()
            assertEquals(suspicious, viewModel.state.value.urlRisk)
        }

    @Test
    fun noWarningIsRecordedAsSuch() =
        runTest(main) {
            val viewModel = viewModel(FakeUrlRiskChecker())

            viewModel.scan(OTHER_URL)
            advanceUntilIdle()

            assertEquals(RiskVerdict.NoWarning, viewModel.state.value.urlRisk)
        }

    @Test
    fun plainTextIsNeverScored() =
        runTest(main) {
            val checker = FakeUrlRiskChecker(verdictFor = { suspicious.right() })
            val viewModel = viewModel(checker)

            viewModel.scan("call me at 555 0100")
            advanceUntilIdle()

            assertTrue(checker.assessed.isEmpty())
            assertNull(viewModel.state.value.urlRisk)
        }

    @Test
    fun scoringRunsOnTheRiskDispatcher() =
        runTest(main) {
            val checker = FakeUrlRiskChecker()
            val viewModel = viewModel(checker)

            viewModel.onIntent(ScanQRCodeScreenIntent.StartScanning)
            viewModel.scan(OTHER_URL)
            advanceUntilIdle()

            assertEquals<List<ContinuationInterceptor?>>(listOf(risk, risk), checker.dispatchers)
        }

    @Test
    fun failedCheckLeavesTheSheetAsItIsAndLogs() =
        runTest(main) {
            val checker = FakeUrlRiskChecker(verdictFor = { RiskCheckError.ScoringFailed("tensor shape").left() })
            val viewModel = viewModel(checker)

            viewModel.scan(PHISHING_URL)
            advanceUntilIdle()

            val state = viewModel.state.value
            assertTrue(state.isSheetVisible)
            assertEquals(ScanResult(PHISHING_URL), state.sheetContent)
            assertNull(state.urlRisk)
            assertEquals(listOf("URL risk check failed: tensor shape"), logged)
        }

    @Test
    fun verdictForADismissedScanDoesNotLandOnTheNextOne() =
        runTest(main) {
            val viewModel = viewModel(FakeUrlRiskChecker(verdictFor = { suspicious.right() }))

            viewModel.scan(PHISHING_URL)
            viewModel.onIntent(ScanQRCodeScreenIntent.DismissSheet)
            viewModel.scan("plain text")
            advanceUntilIdle()

            assertEquals(ScanResult("plain text"), viewModel.state.value.sheetContent)
            assertNull(viewModel.state.value.urlRisk)
        }

    @Test
    fun verdictForAClosedSheetIsDropped() =
        runTest(main) {
            val viewModel = viewModel(FakeUrlRiskChecker(verdictFor = { suspicious.right() }))

            viewModel.scan(PHISHING_URL)
            viewModel.onIntent(ScanQRCodeScreenIntent.DismissSheet)
            advanceUntilIdle()

            assertNull(viewModel.state.value.urlRisk)
        }

    @Test
    fun dismissingClearsTheVerdict() =
        runTest(main) {
            val viewModel = viewModel(FakeUrlRiskChecker(verdictFor = { suspicious.right() }))
            viewModel.scan(PHISHING_URL)
            advanceUntilIdle()
            assertEquals(suspicious, viewModel.state.value.urlRisk)

            viewModel.onIntent(ScanQRCodeScreenIntent.DismissSheet)

            assertNull(viewModel.state.value.urlRisk)
        }

    @Test
    fun startScanningLoadsTheModel() =
        runTest(main) {
            val checker = FakeUrlRiskChecker()
            val viewModel = viewModel(checker)

            viewModel.onIntent(ScanQRCodeScreenIntent.StartScanning)
            advanceUntilIdle()

            assertEquals(1, checker.loads)
            assertTrue(logged.isEmpty())
        }

    @Test
    fun modelThatFailsToLoadIsLoggedAndScanningStillStarts() =
        runTest(main) {
            val missing = RiskCheckError.ModelUnavailable("the model files are not in the app").left()
            val viewModel = viewModel(FakeUrlRiskChecker(loadResult = missing))

            viewModel.onIntent(ScanQRCodeScreenIntent.StartScanning)
            advanceUntilIdle()

            assertEquals(listOf("URL risk check unavailable: the model files are not in the app"), logged)
            assertTrue(viewModel.state.value.isCameraActive)
        }
}
