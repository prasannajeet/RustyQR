package com.p2.apps.rustyqr.bridge

import arrow.core.Either
import arrow.core.flatMap
import arrow.core.left
import arrow.core.raise.either
import arrow.core.right
import com.p2.apps.rustyqr.model.RiskCheckError
import com.p2.apps.rustyqr.model.RiskVerdict
import com.p2.apps.rustyqr.model.UrlRiskChecker
import com.p2.apps.rustyqr.rust.FfiRiskVerdict
import com.p2.apps.rustyqr.rust.FfiUrlRiskChecker
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import rustyqr.composeapp.generated.resources.Res

/** Where `scripts/fetch-model.sh` puts the model in compose resources. */
private const val MODEL_DIR = "files/model"

/**
 * The URL risk check over the Rust core's [FfiUrlRiskChecker].
 *
 * The model files are bundled under `composeResources/files/model/` by `scripts/fetch-model.sh`. They are read and
 * loaded on first use, and the loaded model is kept for as long as this object lives. A failed load is kept too, so
 * a build without the model logs one failure instead of one per scan.
 *
 * Both functions block while native code runs; the caller picks the dispatcher. [readModelFile] reads one file by
 * name and defaults to compose resources.
 */
class RustUrlRiskChecker(
    private val readModelFile: suspend (String) -> ByteArray = { name -> Res.readBytes("$MODEL_DIR/$name") },
) : UrlRiskChecker {
    private val mutex = Mutex()
    private var loaded: Either<RiskCheckError, FfiUrlRiskChecker>? = null

    override suspend fun load(): Either<RiskCheckError, Unit> = checker().map { }

    override suspend fun assess(url: String): Either<RiskCheckError, RiskVerdict> =
        checker().flatMap { loadedChecker ->
            Either
                .catch { loadedChecker.assess(url).toRiskVerdict() }
                .mapLeft { RiskCheckError.ScoringFailed(it.message ?: "Scoring failed") }
        }

    private suspend fun checker(): Either<RiskCheckError, FfiUrlRiskChecker> =
        mutex.withLock { loaded ?: loadChecker().also { loaded = it } }

    private suspend fun loadChecker(): Either<RiskCheckError, FfiUrlRiskChecker> =
        either {
            val files =
                Either
                    .catch { readModelFiles(readModelFile) }
                    .mapLeft { unavailable("the model files are not in the app", it) }
                    .bind()
            val threshold = parseThreshold(files.threshold).bind()
            Either
                .catch { FfiUrlRiskChecker(files.weights, files.tokenizer, files.config, threshold) }
                .mapLeft { unavailable("the model did not load", it) }
                .bind()
        }
}

/** The one risk checker the app uses, so the model is loaded once per process however many screens ask for it. */
val sharedUrlRiskChecker: UrlRiskChecker = RustUrlRiskChecker()

/** The four files `scripts/fetch-model.sh` bundles. */
private class ModelFiles(
    val weights: ByteArray,
    val tokenizer: ByteArray,
    val config: ByteArray,
    val threshold: ByteArray,
)

private suspend fun readModelFiles(read: suspend (String) -> ByteArray): ModelFiles =
    ModelFiles(
        weights = read("model.safetensors"),
        tokenizer = read("tokenizer.json"),
        config = read("config.json"),
        threshold = read("threshold.txt"),
    )

/**
 * The warning threshold from `threshold.txt`, which `scripts/fetch-model.sh` copies from the model's lock file. It
 * must be a number from 0 to 1.
 */
internal fun parseThreshold(bytes: ByteArray): Either<RiskCheckError, Float> {
    val text = bytes.decodeToString().trim()
    val value = text.toFloatOrNull()
    return if (value != null && value in 0f..1f) {
        value.right()
    } else {
        RiskCheckError.ModelUnavailable("threshold.txt holds \"$text\", not a number from 0 to 1").left()
    }
}

private fun unavailable(
    what: String,
    cause: Throwable,
): RiskCheckError = RiskCheckError.ModelUnavailable("$what: ${cause.message ?: cause::class.simpleName}")

private fun FfiRiskVerdict.toRiskVerdict(): RiskVerdict =
    when (this) {
        is FfiRiskVerdict.Suspicious -> RiskVerdict.Suspicious(score)
        is FfiRiskVerdict.NoWarning -> RiskVerdict.NoWarning
    }
