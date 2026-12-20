package fixtures.unstablecomposableparameter

import androidx.compose.runtime.Composable

data class BadModel(var x: Int)

@Suppress("UnstableComposableParameter")
@Composable
fun Suppressed(m: BadModel) {}
