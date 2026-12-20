package fixture.freshkey

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import kotlinx.coroutines.flow.Flow

class Token

@Composable
fun Positives(events: Flow<Int>, onEvent: (Int) -> Unit) {
    LaunchedEffect(Any()) { events.collect { onEvent(it) } } // EXPECT
    val re = remember(Regex("[0-9]+")) { Regex("[0-9]+") } // EXPECT
    DisposableEffect(Token()) { onDispose { } } // EXPECT
    val n = produceState(0, arrayOf(1, 2)) { value = 1 } // EXPECT
    val fresh = Any()
    LaunchedEffect(fresh) { } // EXPECT
    val s = rememberSaveable(object : Runnable { override fun run() {} }) { 1 } // EXPECT
    key(IntArray(2)) { onEvent(re.pattern.length + n.value + s) } // EXPECT
}
