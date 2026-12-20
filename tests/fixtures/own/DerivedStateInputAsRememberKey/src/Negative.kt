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
