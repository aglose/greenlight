package fixture.animread

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp

@Composable
fun Negatives(enabled: Boolean, target: Float, animScale: Float) {
    // constant-per-interaction value, not an animation
    Box(Modifier.alpha(if (enabled) 1f else 0.4f))
    // plain state, not an animation source
    val plain = remember { mutableFloatStateOf(1f) }
    Box(Modifier.alpha(plain.floatValue))
    // lambda form
    val a by animateFloatAsState(target, label = "a")
    Box(Modifier.graphicsLayer { alpha = a })
    // offset belongs to UseOfNonLambdaOffsetOverload
    val x by animateFloatAsState(target, label = "x")
    Box(Modifier.offset(x = x.dp))
    // also read in composition elsewhere: no gain
    val b by animateFloatAsState(target, label = "b")
    Text("$b")
    Box(Modifier.alpha(b))
    // also read in composition by an `if` condition
    val g by animateFloatAsState(target, label = "g")
    if (g > 0f) Box(Modifier.alpha(g))
    // Brush overload
    val c by animateColorAsState(Color.Red, label = "c")
    Box(Modifier.background(Brush.verticalGradient(listOf(c, Color.Black))))
    // parameter, not a local animation
    Box(Modifier.scale(animScale))
    // drawn in draw phase
    val d by animateColorAsState(Color.Blue, label = "d")
    Box(Modifier.drawBehind { drawRect(d) })
    // Canvas lambda is not composition
    val e by animateFloatAsState(target, label = "e")
    Canvas(Modifier) { drawCircle(Color.Red, alpha = e) }
    // project extension with the same name
    Box(Modifier.myAlpha(a))
}

fun Modifier.myAlpha(v: Float): Modifier = this.then(Modifier.alpha(v))
