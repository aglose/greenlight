package fixtures.derivedstateinputasrememberkey

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember

@Composable
fun Badge(count: State<Int>, listState: LazyListState) {
    val show = remember(count.value) { derivedStateOf { count.value > 0 } }
    val atTop = remember(listState.firstVisibleItemIndex) { derivedStateOf { listState.firstVisibleItemIndex == 0 } }
    val local by remember { mutableIntStateOf(0) }
    val positive = remember(local) { derivedStateOf { local > 0 } }
    println(show.value && atTop.value && positive.value)
}
