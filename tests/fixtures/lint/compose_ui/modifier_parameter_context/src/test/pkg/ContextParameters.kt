package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

// UAST lists the context parameters of a function first.
context(outer: Modifier)
@Composable
fun ContextModifier(inner: Modifier = Modifier) {
}

context(outer: Modifier)
@Composable
fun OnlyContext() {
}

context(modifier: Modifier)
@Composable
fun NamedModifier(first: Int = 1, inner: Modifier = Modifier) {
}

context(count: Int)
@Composable
fun OtherContext(first: Int = 1, inner: Modifier = Modifier) {
}

context(count: Int)
@Composable
fun FineWithContext(modifier: Modifier = Modifier, last: Int = 1) {
}

context(_: Modifier)
@Composable
fun Unnamed(inner: Modifier = Modifier) {
}
