package fixtures.updatedstatevalueaseffectkey

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState

@Composable
fun Good(id: String, onTimeout: () -> Unit) {
    val latestOnTimeout by rememberUpdatedState(onTimeout)
    LaunchedEffect(id) {
        latestOnTimeout()
    }
}

// Dual use: `isSelecting` is read in a remembered callback outside LaunchedEffect, so
// rememberUpdatedState is needed there while LaunchedEffect legitimately restarts on it.
@Composable
fun DualUse(selecting: Boolean) {
    val isSelecting by rememberUpdatedState(selecting)
    val check = remember { { isSelecting } }
    LaunchedEffect(isSelecting) {
        if (!isSelecting) println(check())
    }
}
