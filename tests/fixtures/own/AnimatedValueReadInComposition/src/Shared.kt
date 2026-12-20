package fixture.animread

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.scale

// A second read in a lambda that is not composable would not count, but the overloads of
// `LinearProgressIndicator` (`progress: Float` and `progress: () -> Float`) disagree, so whether
// `{ shown }` runs in composition is not known: taken as a composition read, silent. (The
// specification reports this case.)
@Composable
fun Progress(loading: Boolean) {
    val shown by animateFloatAsState(if (loading) 1f else 0f, label = "shown")
    LinearProgressIndicator(progress = { shown }, modifier = Modifier.alpha(shown))
}

// Two reads, each in a call this rule reports: both reported.
@Composable
fun Both(big: Boolean) {
    val k by animateFloatAsState(if (big) 1.5f else 1f, label = "k")
    Box(Modifier.scale(k)) // EXPECT
    Box(Modifier.alpha(k / 1.5f)) // EXPECT
}

// The value also passed to a function of the project: read in composition there. Silent.
@Composable
fun Passed(big: Boolean) {
    val k by animateFloatAsState(if (big) 1.5f else 1f, label = "k")
    Box(Modifier.scale(k))
    Label(k)
}

@Composable
fun Label(v: Float) {
    Box(Modifier.alpha(v))
}
