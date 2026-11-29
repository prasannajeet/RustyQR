package com.p2.apps.rustyqr.model

import arrow.core.Either

/**
 * What the on-device risk check says about a scanned URL.
 *
 * There is deliberately no "safe" verdict. A low score means the model found nothing, not that the link is safe, so
 * the app shows nothing for [NoWarning] and the UI has no way to show approval by mistake.
 */
sealed interface RiskVerdict {
    /** The score reached the model's threshold. [score] is the model's phishing probability, from 0 to 1. */
    data class Suspicious(
        val score: Float,
    ) : RiskVerdict

    /** The score stayed below the threshold. */
    data object NoWarning : RiskVerdict
}

/** Why the risk check gave no verdict. [reason] is English text for the log and is never shown to the user. */
sealed interface RiskCheckError {
    val reason: String

    /** The model files are missing from the app, or the model could not be loaded from them. */
    data class ModelUnavailable(
        override val reason: String,
    ) : RiskCheckError

    /** The model is loaded but could not score this URL. */
    data class ScoringFailed(
        override val reason: String,
    ) : RiskCheckError
}

/**
 * The URL risk check, as the Scan screen needs it: a phishing model that runs on the device, with no network call.
 *
 * [com.p2.apps.rustyqr.bridge.RustUrlRiskChecker] runs it through the Rust core; ViewModel tests use a fake. Both
 * functions block while native code runs, so call them on a background dispatcher.
 */
interface UrlRiskChecker {
    /** Loads the model if it is not loaded yet. Later calls return the first result without loading again. */
    suspend fun load(): Either<RiskCheckError, Unit>

    /** Scores [url] and applies the model's threshold, loading the model first if needed. */
    suspend fun assess(url: String): Either<RiskCheckError, RiskVerdict>
}
