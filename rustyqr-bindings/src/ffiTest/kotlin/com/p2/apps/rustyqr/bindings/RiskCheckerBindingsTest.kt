package com.p2.apps.rustyqr.bindings

import com.p2.apps.rustyqr.rust.FfiRiskException
import com.p2.apps.rustyqr.rust.FfiUrlRiskChecker
import kotlin.test.Test
import kotlin.test.assertFailsWith

/** Outside the 0 to 1 range a risk score lives in. */
private const val THRESHOLD_ABOVE_ONE = 1.5f
private const val VALID_THRESHOLD = 0.5f

/**
 * The risk checker's constructor and errors through the generated bindings. A model can't be loaded here (these tests
 * have no files), so they check what crosses the boundary when loading fails: each Rust error arrives as its own
 * exception class.
 */
class RiskCheckerBindingsTest {
    @Test
    fun thresholdAboveOneFailsWithInvalidScore() {
        assertFailsWith<FfiRiskException.InvalidScore> {
            FfiUrlRiskChecker(byteArrayOf(), byteArrayOf(), byteArrayOf(), THRESHOLD_ABOVE_ONE)
        }
    }

    @Test
    fun unreadableConfigFailsWithInvalidInput() {
        assertFailsWith<FfiRiskException.InvalidInput> {
            FfiUrlRiskChecker(byteArrayOf(), "{}".encodeToByteArray(), "{}".encodeToByteArray(), VALID_THRESHOLD)
        }
    }
}
