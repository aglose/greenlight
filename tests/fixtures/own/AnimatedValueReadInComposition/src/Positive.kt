package fixture.animread

import androidx.compose.animation.animateColor
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.updateTransition
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp

@Composable
fun Dot() {
    val t = rememberInfiniteTransition(label = "dot")
    val alpha by t.animateFloat(1f, 0f, infiniteRepeatable(tween(1000), RepeatMode.Reverse), label = "a")
    Box(Modifier.size(8.dp).alpha(alpha)) // EXPECT
}

@Composable
fun Chevron(open: Boolean) {
    val turn by animateFloatAsState(if (open) 180f else 0f, label = "turn")
    Box(Modifier.rotate(turn)) // EXPECT
}

@Composable
fun Pulse(on: Boolean) {
    val s = animateFloatAsState(if (on) 1.2f else 1f, label = "s")
    Box(Modifier.scale(s.value)) // EXPECT
}

@Composable
fun Slide() {
    val x = remember { Animatable(0f) }
    LaunchedEffect(Unit) { x.animateTo(100f) }
    Box(Modifier.graphicsLayer(translationX = x.value)) // EXPECT
}

@Composable
fun Tint(selected: Boolean) {
    val bg by animateColorAsState(if (selected) Color.Red else Color.Gray, label = "bg")
    Box(Modifier.background(bg)) // EXPECT
}

@Composable
fun Flash(on: Boolean) {
    val tr = updateTransition(on, label = "flash")
    val c by tr.animateColor(label = "c") { if (it) Color.White else Color.Black }
    Box(Modifier.size(4.dp).background(c, androidx.compose.foundation.shape.CircleShape)) // EXPECT (no fix: shape)
}

// Review 25: a comment inside the call: reported, but no edit (it would drop the comment).
@Composable
fun Commented(on: Boolean) {
    val a by animateFloatAsState(if (on) 1f else 0f, label = "a")
    Box(Modifier.alpha(/* opacity */ a)) // EXPECT (no fix: comment)
}
