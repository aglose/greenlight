package fixtures.derivedstateinputasrememberkey

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.remember

@Suppress("DerivedStateInputAsRememberKey")
@Composable
fun Suppressed(count: State<Int>) {
    val show = remember(count.value) { derivedStateOf { count.value > 0 } }
    println(show.value)
}
