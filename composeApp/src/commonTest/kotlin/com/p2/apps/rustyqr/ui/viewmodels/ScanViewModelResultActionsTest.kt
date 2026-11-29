package com.p2.apps.rustyqr.ui.viewmodels

import com.p2.apps.rustyqr.model.CameraPermissions
import com.p2.apps.rustyqr.model.ScanResult
import com.p2.apps.rustyqr.ui.mvi.ScanQRCodeScreenIntent
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private const val URL = "https://example.com/login"
private const val TEXT = "hello"
private const val CLIP_LABEL = "Scanned QR code"

/** The haptic tap, Open and Copy: the ViewModel asks [ResultActions] for each, about the result the sheet shows. */
@OptIn(ExperimentalCoroutinesApi::class)
class ScanViewModelResultActionsTest {
    private object GrantedPermissions : CameraPermissions {
        override fun isGranted() = true

        override fun isPermanentlyDenied() = false

        override fun request(onResult: (Boolean) -> Unit) = onResult(true)

        override fun openSettings() = Unit
    }

    private val dispatcher = StandardTestDispatcher()
    private val actions = FakeResultActions()
    private val viewModel =
        ScanViewModel(
            GrantedPermissions,
            riskChecker = FakeUrlRiskChecker(),
            riskDispatcher = dispatcher,
            actions = actions,
        )

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(dispatcher)
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private fun scan(content: String) = viewModel.onIntent(ScanQRCodeScreenIntent.FrameDecoded(ScanResult(content)))

    @Test
    fun aDecodeTapsOnceAndALaterDecodeUnderTheSheetDoesNot() {
        scan(URL)
        scan(TEXT)

        assertEquals(1, actions.hapticTaps)
    }

    @Test
    fun openOpensTheUrlTheSheetShows() {
        scan(URL)

        viewModel.onIntent(ScanQRCodeScreenIntent.OpenContent)

        assertEquals(listOf(URL), actions.opened)
    }

    @Test
    fun openNeverOpensText() {
        scan(TEXT)

        viewModel.onIntent(ScanQRCodeScreenIntent.OpenContent)

        assertTrue(actions.opened.isEmpty())
    }

    @Test
    fun openAfterTheSheetClosesOpensNothing() {
        scan(URL)
        viewModel.onIntent(ScanQRCodeScreenIntent.DismissSheet)

        viewModel.onIntent(ScanQRCodeScreenIntent.OpenContent)

        assertTrue(actions.opened.isEmpty())
    }

    @Test
    fun copyCopiesTheResultWithItsLabel() {
        scan(TEXT)

        viewModel.onIntent(ScanQRCodeScreenIntent.CopyContent(CLIP_LABEL))

        assertEquals(listOf(CLIP_LABEL to TEXT), actions.copied)
    }

    @Test
    fun copyAfterTheSheetClosesCopiesNothing() {
        scan(TEXT)
        viewModel.onIntent(ScanQRCodeScreenIntent.DismissSheet)

        viewModel.onIntent(ScanQRCodeScreenIntent.CopyContent(CLIP_LABEL))

        assertTrue(actions.copied.isEmpty())
    }
}
