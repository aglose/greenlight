package fixture.flows

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import kotlinx.coroutines.flow.StateFlow

// Another multiplatform target's code may have no lifecycle owner. Silent.
@Composable
fun C(f: StateFlow<Int>) {
    val x by f.collectAsState()
    Text("$x")
}
