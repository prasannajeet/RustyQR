package com.p2.apps.rustyqr.bindings

import com.p2.apps.rustyqr.rust.FfiRiskException
import com.p2.apps.rustyqr.rust.FfiUrlRiskChecker
import kotlin.test.Test
import kotlin.test.assertFailsWith

/**
 * The risk checker's constructor and errors through the generated bindings. A model can't be loaded here (these tests
 * have no files), so they check what crosses the boundary when loading fails: each Rust error arrives as its own
 * exception class.
 */
class RiskCheckerBindingsTest {
    @Test
    fun thresholdAboveOneFailsWithInvalidScore() {
        assertFailsWith<FfiRiskException.InvalidScore> {
            FfiUrlRiskChecker(byteArrayOf(), byteArrayOf(), byteArrayOf(), 1.5f)
        }
    }

    @Test
    fun unreadableConfigFailsWithInvalidInput() {
        assertFailsWith<FfiRiskException.InvalidInput> {
            FfiUrlRiskChecker(byteArrayOf(), "{}".encodeToByteArray(), "{}".encodeToByteArray(), 0.5f)
        }
    }
}
