package com.p2.apps.rustyqr.camera

import arrow.core.Either
import arrow.core.left
import arrow.core.right
import com.p2.apps.rustyqr.model.CameraFailure
import com.p2.apps.rustyqr.model.QrDecoder
import com.p2.apps.rustyqr.model.QrError
import com.p2.apps.rustyqr.model.ScanResult
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertSame
import kotlin.test.assertTrue

class FrameDispatcherTest {
    private val mainQueue = ArrayDeque<() -> Unit>()
    private var scanning = true
    private var decodedSink: (ScanResult) -> Unit = {}
    private var readySink: () -> Unit = {}
    private var errorSink: (CameraFailure) -> Unit = {}

    /** What the fake decoder answers, and every frame it was given, as (pixels, width, height). */
    private var decodeAnswer: Either<QrError, ScanResult> = QrError.DecodingFailed("no code").left()
    private val decodedFrames = mutableListOf<Triple<ByteArray, Int, Int>>()

    private val dispatcher =
        FrameDispatcher(
            isScanning = { scanning },
            onQrDecoded = { decodedSink(it) },
            onCameraReady = { readySink() },
            onCameraError = { errorSink(it) },
            postToMain = { mainQueue.addLast(it) },
        )

    private val decoder =
        QrDecoder { pixels, width, height ->
            decodedFrames += Triple(pixels, width, height)
            decodeAnswer
        }

    private fun runMain() {
        while (mainQueue.isNotEmpty()) mainQueue.removeFirst()()
    }

    @Test
    fun decodeHandsTheFrameToTheDecoderAndDeliversAFoundCode() {
        val delivered = mutableListOf<String>()
        decodedSink = { delivered += it.content }
        decodeAnswer = ScanResult("found").right()
        val pixels = ByteArray(6)

        val result = dispatcher.decode(decoder, pixels, width = 3, height = 2)
        runMain()

        assertEquals(1, decodedFrames.size)
        assertSame(pixels, decodedFrames.single().first)
        assertEquals(3 to 2, decodedFrames.single().second to decodedFrames.single().third)
        assertEquals(decodeAnswer, result)
        assertEquals(listOf("found"), delivered)
    }

    @Test
    fun decodeDeliversNothingWhenTheFrameHoldsNoCode() {
        val delivered = mutableListOf<String>()
        decodedSink = { delivered += it.content }

        val result = dispatcher.decode(decoder, ByteArray(1), width = 1, height = 1)
        runMain()

        assertTrue(result.isLeft())
        assertEquals(emptyList(), delivered)
    }

    @Test
    fun aCodeDecodedAfterCloseIsNotDelivered() {
        val delivered = mutableListOf<String>()
        decodedSink = { delivered += it.content }
        decodeAnswer = ScanResult("late").right()
        dispatcher.close()

        dispatcher.decode(decoder, ByteArray(1), width = 1, height = 1)
        runMain()

        assertEquals(emptyList(), delivered)
    }

    @Test
    fun decodeCallbackIsInvokedWhenThePostedWorkRunsNotWhenTheResultIsDelivered() {
        val first = mutableListOf<String>()
        val second = mutableListOf<String>()
        decodedSink = { first += it.content }
        dispatcher.deliver(ScanResult("a"))
        decodedSink = { second += it.content }
        runMain()
        assertEquals(emptyList(), first)
        assertEquals(listOf("a"), second)
    }

    @Test
    fun readyCallbackIsInvokedWhenThePostedWorkRunsAndFiresOnce() {
        var firstCalls = 0
        var secondCalls = 0
        readySink = { firstCalls++ }
        dispatcher.onFrame()
        readySink = { secondCalls++ }
        runMain()
        dispatcher.onFrame()
        runMain()
        assertEquals(0, firstCalls)
        assertEquals(1, secondCalls)
    }

    @Test
    fun scanningFlagIsReadPerFrame() {
        assertTrue(dispatcher.onFrame())
        scanning = false
        assertFalse(dispatcher.onFrame())
        scanning = true
        assertTrue(dispatcher.onFrame())
    }

    @Test
    fun readyFiresEvenWhileNotScanning() {
        var ready = 0
        readySink = { ready++ }
        scanning = false
        assertFalse(dispatcher.onFrame())
        runMain()
        assertEquals(1, ready)
    }

    @Test
    fun closeDropsPostedAndFutureCallbacks() {
        var calls = 0
        decodedSink = { calls++ }
        readySink = { calls++ }
        dispatcher.onFrame()
        dispatcher.deliver(ScanResult("a"))
        dispatcher.close()
        dispatcher.deliver(ScanResult("b"))
        runMain()
        assertEquals(0, calls)
    }

    @Test
    fun onFrameAfterCloseReturnsFalseAndPostsNothing() {
        dispatcher.close()
        assertFalse(dispatcher.onFrame())
        assertTrue(mainQueue.isEmpty())
    }

    @Test
    fun failureCallbackIsInvokedWhenThePostedWorkRunsAndFiresOnce() {
        val first = mutableListOf<CameraFailure>()
        val second = mutableListOf<CameraFailure>()
        errorSink = { first += it }
        dispatcher.fail(CameraFailure.NoCamera)
        errorSink = { second += it }
        dispatcher.fail(CameraFailure.CouldNotStart)
        runMain()
        assertEquals(emptyList(), first)
        assertEquals(listOf(CameraFailure.NoCamera), second)
    }

    @Test
    fun failureAfterCloseOrPostedBeforeCloseIsDropped() {
        var calls = 0
        errorSink = { calls++ }
        dispatcher.fail(CameraFailure.NoCamera)
        dispatcher.close()
        runMain()
        dispatcher.fail(CameraFailure.CouldNotStart)
        runMain()
        assertEquals(0, calls)
    }

    @Test
    fun afterFailureFramesAreNotDecodedAndNoReadyIsPosted() {
        var ready = 0
        readySink = { ready++ }
        dispatcher.fail(CameraFailure.CouldNotStart)

        assertFalse(dispatcher.onFrame())
        runMain()

        assertEquals(0, ready)
    }

    @Test
    fun readyPostedBeforeFailureIsDropped() {
        var ready = 0
        readySink = { ready++ }
        dispatcher.onFrame()
        dispatcher.fail(CameraFailure.CouldNotStart)
        runMain()
        assertEquals(0, ready)
    }

    @Test
    fun readyThenFailureBothFireInOrder() {
        val events = mutableListOf<String>()
        readySink = { events += "ready" }
        errorSink = { events += "error" }
        dispatcher.onFrame()
        runMain()
        dispatcher.fail(CameraFailure.CouldNotStart)
        runMain()
        assertEquals(listOf("ready", "error"), events)
    }

    @Test
    fun deliverAfterFailureIsDropped() {
        var decoded = 0
        decodedSink = { decoded++ }
        dispatcher.deliver(ScanResult("in flight"))
        dispatcher.fail(CameraFailure.CouldNotStart)
        dispatcher.deliver(ScanResult("late"))
        runMain()
        assertEquals(0, decoded)
    }
}
