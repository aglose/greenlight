package fixtures.updatedstatevalueaseffectkey

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState

@Composable
fun Timer(onTimeout: () -> Unit, label: String) {
    val latestOnTimeout by rememberUpdatedState(onTimeout)
    LaunchedEffect(latestOnTimeout) {
        latestOnTimeout()
    }
    val latestLabel = rememberUpdatedState(label)
    DisposableEffect(latestLabel.value) {
        onDispose {}
    }
}
