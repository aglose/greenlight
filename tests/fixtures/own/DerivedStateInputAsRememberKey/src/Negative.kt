package fixtures.derivedstateinputasrememberkey

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.remember

@Composable
fun Good(count: State<Int>, threshold: Int) {
    // Plain non-State parameter as key is RIGHT.
    val show = remember(threshold) { derivedStateOf { count.value > threshold } }
    // Keyless remember is RIGHT.
    val nonZero = remember { derivedStateOf { count.value > 0 } }
    // Keying on State object identity itself (not `.value`) is RIGHT.
    val byRef = remember(count) { derivedStateOf { count.value > 0 } }
    println(show.value && nonZero.value && byRef.value)
}

// Indirect capture: derivedStateOf reads `filter`, NOT `query` directly, so removing `query` breaks updates!
data class ParcelFilter(val q: String)
@Composable
fun IndirectCapture(queryState: State<String>, items: List<String>) {
    val filter = ParcelFilter(queryState.value)
    val shown = remember(queryState.value) { derivedStateOf { items.filter { it.contains(filter.q) } } }
    println(shown.value)
}
