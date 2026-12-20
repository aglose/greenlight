package fixtures.freshunstablecomposablearg

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember

data class StableFilter(val query: String)

@Composable
fun GoodActionRow(actions: List<String>) {}

@Composable
fun StableBar(filter: StableFilter) {}

@Composable
fun GoodHeader() {
    val actions = remember { listOf("Share", "Save") }
    GoodActionRow(actions = actions)
    // Empty singleton listOf() is stable.
    GoodActionRow(actions = listOf())
    // Stable model constructor is fine.
    StableBar(filter = StableFilter("all"))
}
