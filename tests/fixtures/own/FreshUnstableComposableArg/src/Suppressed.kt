package fixtures.freshunstablecomposablearg

import androidx.compose.runtime.Composable

@Composable
fun ActionRow2(actions: List<String>) {}

@Suppress("FreshUnstableComposableArg")
@Composable
fun Suppressed() {
    ActionRow2(actions = listOf("Share", "Save"))
}
