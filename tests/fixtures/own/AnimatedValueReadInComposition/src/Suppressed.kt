package fixture.animread

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha

@Suppress("AnimatedValueReadInComposition")
@Composable
fun ById(on: Boolean) {
    val a by animateFloatAsState(if (on) 1f else 0f, label = "a")
    Box(Modifier.alpha(a))
}

@Suppress("greenlight:AnimatedValueReadInComposition")
@Composable
fun ByPrefixedId(on: Boolean) {
    val a by animateFloatAsState(if (on) 1f else 0f, label = "a")
    Box(Modifier.alpha(a))
}

@Suppress("compose-performance")
@Composable
fun BySet(on: Boolean) {
    val a by animateFloatAsState(if (on) 1f else 0f, label = "a")
    Box(Modifier.alpha(a))
}

@Suppress("UseOfNonLambdaOffsetOverload")
@Composable
fun NotSuppressed(on: Boolean) {
    val a by animateFloatAsState(if (on) 1f else 0f, label = "a")
    Box(Modifier.alpha(a))
}
