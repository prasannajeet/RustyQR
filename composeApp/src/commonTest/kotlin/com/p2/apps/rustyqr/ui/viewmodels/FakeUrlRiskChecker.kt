package com.p2.apps.rustyqr.ui.viewmodels

import arrow.core.Either
import arrow.core.right
import com.p2.apps.rustyqr.model.RiskCheckError
import com.p2.apps.rustyqr.model.RiskVerdict
import com.p2.apps.rustyqr.model.UrlRiskChecker
import kotlinx.coroutines.currentCoroutineContext
import kotlin.coroutines.ContinuationInterceptor

/**
 * A [UrlRiskChecker] whose answers come from the test. It records every call and the dispatcher each one ran on, so a
 * test can check the work left the main thread.
 */
internal class FakeUrlRiskChecker(
    private val loadResult: Either<RiskCheckError, Unit> = Unit.right(),
    private val verdictFor: (String) -> Either<RiskCheckError, RiskVerdict> = { RiskVerdict.NoWarning.right() },
) : UrlRiskChecker {
    var loads = 0
        private set
    val assessed = mutableListOf<String>()
    val dispatchers = mutableListOf<ContinuationInterceptor?>()

    override suspend fun load(): Either<RiskCheckError, Unit> {
        loads++
        dispatchers += currentCoroutineContext()[ContinuationInterceptor]
        return loadResult
    }

    override suspend fun assess(url: String): Either<RiskCheckError, RiskVerdict> {
        assessed += url
        dispatchers += currentCoroutineContext()[ContinuationInterceptor]
        return verdictFor(url)
    }
}
