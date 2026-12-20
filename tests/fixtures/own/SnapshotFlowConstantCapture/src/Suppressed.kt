package fixtures.snapshotflowconstantcapture

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow

@Suppress("SnapshotFlowConstantCapture")
@Composable
fun Suppressed(query: String) {
    LaunchedEffect(Unit) {
        snapshotFlow { query }.collect {}
    }
}
