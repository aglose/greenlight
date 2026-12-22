package app

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.runtime.Composable
import androidx.wear.compose.remote.material3.RemoteText

@RemoteComposable
@Composable
fun Texts(style: RemoteTextStyle, family: RemoteFontFamily?) {
    RemoteText("plain".rs)
    RemoteText(text = "styled".rs, style = style)
    RemoteText(text = "named".rs, fontFamily = RemoteFontFamily.SansSerif)
    RemoteText(
        text = "own line".rs,
        fontFamily = RemoteFontFamily.SansSerif,
        maxLines = 2,
    )
    RemoteText(
        // Before the argument.
        fontFamily = family,
        text = "first".rs,
    )
    RemoteText("positional".rs, RemoteModifier, null, null, null, null, RemoteFontFamily.Serif)
    RemoteText("null".rs, fontFamily = null)
    RemoteText("parentheses".rs, fontFamily = (RemoteFontFamily.Serif))
    RemoteText("elvis".rs, fontFamily = family ?: RemoteFontFamily.Serif)
    RemoteText("if".rs, fontFamily = if (family == null) RemoteFontFamily.Serif else family)
    RemoteText("when".rs, fontFamily = when (family) { null -> RemoteFontFamily.Serif; else -> family })
    RemoteText("not null".rs, fontFamily = family!!)
    RemoteText("cast".rs, fontFamily = family as RemoteFontFamily)
    RemoteText("call".rs, fontFamily = family())
    RemoteText("lambda".rs, fontFamily = run { family })
    RemoteText("annotated".rs, fontFamily = @Suppress("unused") family)
    RemoteText("escaped".rs, `fontFamily` = family)
    RemoteText("spaced".rs, fontFamily   =   family)
    RemoteText(style = style.copy(fontFamily = family), text = "both".rs, fontFamily = family)
    androidx.wear.compose.remote.material3.RemoteText("qualified".rs, fontFamily = family)
    androidx.compose.remote.creation.compose.layout.RemoteText("qualified".rs, fontFamily = family)
    @Suppress("WearWidgetCustomFontFamily")
    RemoteText("suppressed".rs, fontFamily = family)
    listOf("a", "b").forEach { RemoteText(it.rs, fontFamily = family) }
}

fun family(): RemoteFontFamily = RemoteFontFamily.Monospace
