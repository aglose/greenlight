package fixture.flows

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import kotlinx.coroutines.flow.StateFlow

@Suppress("CollectAsStateWithoutLifecycle")
@Composable
fun ById(f: StateFlow<Int>) {
    val x by f.collectAsState()
    Text("$x")
}

@Suppress("greenlight:CollectAsStateWithoutLifecycle")
@Composable
fun ByPrefixedId(f: StateFlow<Int>) {
    val x by f.collectAsState()
    Text("$x")
}

@Suppress("compose-performance")
@Composable
fun BySet(f: StateFlow<Int>) {
    val x by f.collectAsState()
    Text("$x")
}

@Suppress("StateFlowValueCalledInComposition")
@Composable
fun NotSuppressed(f: StateFlow<Int>) {
    val x by f.collectAsState()
    Text("$x")
}
