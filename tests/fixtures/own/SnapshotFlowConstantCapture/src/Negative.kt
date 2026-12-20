package fixtures.snapshotflowconstantcapture

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow

@Composable
fun GoodDelegated(query: String) {
    val latest by rememberUpdatedState(query)
    LaunchedEffect(Unit) {
        snapshotFlow { latest }.collect {}
    }
}

@Composable
fun GoodState(state: State<String>) {
    LaunchedEffect(Unit) {
        snapshotFlow { state.value }.collect {}
    }
}
