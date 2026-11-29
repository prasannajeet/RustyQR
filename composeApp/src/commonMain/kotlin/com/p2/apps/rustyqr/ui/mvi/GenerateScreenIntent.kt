package com.p2.apps.rustyqr.ui.mvi

/**
 * User intents for the Generate screen.
 */
sealed interface GenerateScreenIntent {
    data class UpdateText(
        val text: String,
    ) : GenerateScreenIntent

    data object Generate : GenerateScreenIntent

    data object ClearResult : GenerateScreenIntent

    data object ClearError : GenerateScreenIntent

    data object ShareQr : GenerateScreenIntent

    data object SaveQr : GenerateScreenIntent

    data object ClearMessage : GenerateScreenIntent
}
