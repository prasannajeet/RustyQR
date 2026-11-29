package com.p2.apps.rustyqr.bridge

import arrow.core.right
import com.p2.apps.rustyqr.model.RiskCheckError
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

/** The parts of the adapter that run without the model: its two small files and a build with no model in it. */
class RustUrlRiskCheckerTest {
    @Test
    fun thresholdIsReadFromTheFile() {
        assertEquals(0.875f.right(), parseThreshold("0.875\n".encodeToByteArray()))
        assertEquals(1f.right(), parseThreshold("1".encodeToByteArray()))
    }

    @Test
    fun thresholdMustBeANumberFromZeroToOne() {
        for (text in listOf("1.5", "-0.1", "NaN", "", "high")) {
            assertIs<RiskCheckError.ModelUnavailable>(parseThreshold(text.encodeToByteArray()).leftOrNull(), text)
        }
    }

    @Test
    fun fileListGivesOneNamePerLineAndSkipsBlanks() {
        val listed = parseFileList("model.safetensors\r\n  tokenizer.json \n\nconfig.json\n".encodeToByteArray())
        assertEquals(listOf("model.safetensors", "tokenizer.json", "config.json"), listed)
        assertEquals(emptyList<String>(), parseFileList(ByteArray(0)))
    }

    @Test
    fun missingModelIsUnavailableAndOnlyLookedForOnce() =
        runTest {
            val asked = mutableListOf<String>()
            val readModelFile: suspend (String) -> ByteArray = { name ->
                asked += name
                error("files/model/$name is not bundled")
            }
            val checker = RustUrlRiskChecker(readModelFile)

            val loaded = checker.load()
            val assessed = checker.assess("https://example.com")

            val error = assertIs<RiskCheckError.ModelUnavailable>(loaded.leftOrNull())
            assertTrue("is not bundled" in error.reason, error.reason)
            assertEquals(error, assessed.leftOrNull())
            assertEquals(listOf("files.txt"), asked)
        }
}
