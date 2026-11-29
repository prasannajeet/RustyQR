package com.p2.apps.rustyqr.bindings

import com.p2.apps.rustyqr.rust.FfiQrException
import com.p2.apps.rustyqr.rust.contentFits
import com.p2.apps.rustyqr.rust.decodeQrFromRaw
import com.p2.apps.rustyqr.rust.generatePng
import com.p2.apps.rustyqr.rust.getLibraryVersion
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

internal const val QR_SIZE_PX = 256u
private const val CONTENT = "hello"
private const val FRAME_SIDE_PX = 64

/** Bytes 1 to 3 of every PNG file, after the 0x89 byte. */
private const val PNG_NAME = "PNG"

class BindingsSmokeTest {
    @Test
    fun libraryVersionIsNotBlank() {
        assertTrue(getLibraryVersion().isNotBlank())
    }

    @Test
    fun generatedPngIsAPng() {
        val png = generatePng(CONTENT, QR_SIZE_PX)

        assertEquals(PNG_NAME, png.copyOfRange(1, 1 + PNG_NAME.length).decodeToString())
    }

    @Test
    fun aBlankFrameFailsWithDecodingFailed() {
        val blank = ByteArray(FRAME_SIDE_PX * FRAME_SIDE_PX) { -1 }

        assertFailsWith<FfiQrException.DecodingFailed> {
            decodeQrFromRaw(blank, FRAME_SIDE_PX.toUInt(), FRAME_SIDE_PX.toUInt())
        }
    }

    @Test
    fun emptyContentFailsWithInvalidInput() {
        assertFailsWith<FfiQrException.InvalidInput> {
            generatePng("", QR_SIZE_PX)
        }
    }

    @Test
    fun emptyContentCannotBeChecked() {
        assertFailsWith<FfiQrException.InvalidInput> { contentFits("") }
    }
}
