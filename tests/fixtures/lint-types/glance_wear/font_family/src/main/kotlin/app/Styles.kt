package app.styles

import androidx.compose.remote.creation.compose.state.RemoteColor
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.wear.compose.remote.material3.RemoteMaterialTheme
import androidx.wear.compose.remote.material3.RemoteTypography

val none = RemoteTextStyle()
val colored = RemoteTextStyle(color = RemoteColor(Color.Red))
val named = RemoteTextStyle(color = null, fontFamily = RemoteFontFamily.SansSerif)
val positional = RemoteTextStyle(null, null, null, null, RemoteFontFamily.SansSerif)
val qualified = androidx.compose.remote.creation.compose.text.RemoteTextStyle(fontFamily = RemoteFontFamily.SansSerif)
val inDefault = RemoteTypography(defaultFontFamily = RemoteFontFamily.SansSerif)

fun copies(style: RemoteTextStyle, maybe: RemoteTextStyle?): List<RemoteTextStyle?> = listOf(
    style.copy(color = null),
    style.copy(fontFamily = RemoteFontFamily.Monospace),
    style.copy(
        color = null,
        fontFamily = RemoteFontFamily.Monospace,
    ),
    style.copy(null, null, null, null, RemoteFontFamily.Monospace),
    maybe?.copy(fontFamily = null),
    maybe!!.copy(fontFamily = null),
    RemoteTextStyle.Default.copy(fontFamily = RemoteFontFamily.Default),
    RemoteTextStyle().copy(fontFamily = RemoteFontFamily.Default).merge(fontFamily = RemoteFontFamily.Default),
    style.merge(style),
    style.merge(null),
    style.merge(other = style),
    style.merge(fontFamily = RemoteFontFamily.Cursive),
    with(style) { copy(fontFamily = RemoteFontFamily.Cursive) },
    style.run { this.merge(fontFamily = RemoteFontFamily.Cursive) },
    style.let { it.copy(fontFamily = RemoteFontFamily.Cursive) },
    style.serif(),
)

fun RemoteTextStyle.serif() = copy(fontFamily = RemoteFontFamily.Serif)

@Composable
fun themed() = RemoteMaterialTheme.typography.bodyLarge.copy(fontFamily = RemoteFontFamily.Serif)

// Compose's own text style is another class.
val composeStyle = TextStyle(fontFamily = FontFamily.Serif).copy(fontFamily = FontFamily.SansSerif)
val composeMerged = composeStyle.merge(fontFamily = FontFamily.SansSerif)

data class Mine(val fontFamily: RemoteFontFamily?) {
    fun merge(fontFamily: RemoteFontFamily?) = Mine(fontFamily)
}

val mine = Mine(fontFamily = null).copy(fontFamily = RemoteFontFamily.Serif).merge(fontFamily = null)
