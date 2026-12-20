package fixtures.updatedstatevalueaseffectkey

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState

@Suppress("UpdatedStateValueAsEffectKey")
@Composable
fun Suppressed(onTimeout: () -> Unit) {
    val latestOnTimeout by rememberUpdatedState(onTimeout)
    LaunchedEffect(latestOnTimeout) {
        latestOnTimeout()
    }
}
