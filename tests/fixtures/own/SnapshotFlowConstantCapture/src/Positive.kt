package fixtures.snapshotflowconstantcapture

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow

@Composable
fun Tracker(query: String, limit: Int) {
    LaunchedEffect(Unit) {
        snapshotFlow { query }.collect {}
        snapshotFlow { Pair(query, limit) }.collect {}
    }
}
