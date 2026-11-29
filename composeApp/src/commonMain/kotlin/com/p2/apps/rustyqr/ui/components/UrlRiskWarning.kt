package com.p2.apps.rustyqr.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Warning
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.p2.apps.rustyqr.model.RiskVerdict
import org.jetbrains.compose.resources.stringResource
import rustyqr.composeapp.generated.resources.Res
import rustyqr.composeapp.generated.resources.scan_risk_body
import rustyqr.composeapp.generated.resources.scan_risk_title

/**
 * The warning the result sheet shows when the risk check flags a scanned URL as likely phishing. For any other
 * [urlRisk], including none, it shows nothing: the app never tells the user a link is safe.
 *
 * It appears after the sheet has opened, so it is a polite live region: screen readers announce it when it arrives.
 * The icon is decorative; the title says the same thing in words.
 */
@Composable
fun UrlRiskWarning(
    urlRisk: RiskVerdict?,
    modifier: Modifier = Modifier,
) {
    if (urlRisk !is RiskVerdict.Suspicious) return
    val error = MaterialTheme.colorScheme.error
    val warningModifier =
        modifier
            .fillMaxWidth()
            .semantics { liveRegion = LiveRegionMode.Polite }
    Surface(
        modifier = warningModifier,
        shape = MaterialTheme.shapes.medium,
        color = error.copy(alpha = 0.15f),
        border = BorderStroke(width = 1.dp, color = error.copy(alpha = 0.3f)),
    ) {
        Row(
            modifier = Modifier.padding(16.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Icon(
                imageVector = Icons.Outlined.Warning,
                contentDescription = null,
                tint = error,
            )
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    text = stringResource(Res.string.scan_risk_title),
                    style = MaterialTheme.typography.titleSmall,
                    color = error,
                )
                Text(
                    text = stringResource(Res.string.scan_risk_body),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurface,
                )
            }
        }
    }
}
