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
 * have no model files), so they check what crosses the boundary when loading fails: each Rust error arrives as its
 * own exception class. The files cross as a map from file name to bytes, so nothing here knows the model's format.
 */
class RiskCheckerBindingsTest {
    @Test
    fun thresholdAboveOneFailsWithInvalidScore() {
        assertFailsWith<FfiRiskException.InvalidScore> {
            FfiUrlRiskChecker(emptyMap(), THRESHOLD_ABOVE_ONE)
        }
    }

    @Test
    fun missingModelFilesFailWithInvalidInput() {
        assertFailsWith<FfiRiskException.InvalidInput> {
            FfiUrlRiskChecker(mapOf("unrelated.txt" to byteArrayOf(1)), VALID_THRESHOLD)
        }
    }
}
