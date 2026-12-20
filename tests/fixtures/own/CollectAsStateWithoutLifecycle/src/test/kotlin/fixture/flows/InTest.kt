package fixture.flows

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import kotlinx.coroutines.flow.StateFlow

// A test source. Silent.
@Composable
fun T(f: StateFlow<Int>) {
    val x by f.collectAsState()
    Text("$x")
}
