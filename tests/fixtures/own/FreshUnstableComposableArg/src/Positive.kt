package fixtures.freshunstablecomposablearg

import androidx.compose.runtime.Composable

data class MutableFilter(var query: String)

@Composable
fun ActionRow(actions: List<String>) {}

@Composable
fun FilterBar(filter: MutableFilter) {}

@Composable
fun Header() {
    ActionRow(actions = listOf("Share", "Save"))
    FilterBar(filter = MutableFilter("all"))
}
