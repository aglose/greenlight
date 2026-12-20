package fixture.flows

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import kotlinx.coroutines.flow.StateFlow

class PainterScope(val state: StateFlow<Int>)

@Composable
fun WithPainter(content: @Composable PainterScope.() -> Unit) {
    content(PainterScope(kotlinx.coroutines.flow.MutableStateFlow(0)))
}

// A member of a lambda's implicit receiver: owned by the composable that made it. Silent.
@Composable
fun Image() {
    WithPainter {
        val s by state.collectAsState()
        Text("$s")
    }
}
