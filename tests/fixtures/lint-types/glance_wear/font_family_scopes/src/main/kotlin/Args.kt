package args
import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.*
import androidx.compose.remote.creation.compose.text.RemoteFontFamily as F
import androidx.compose.runtime.*
import androidx.wear.compose.remote.material3.RemoteText
import androidx.wear.compose.remote.material3.LocalRemoteTextStyle
import androidx.compose.remote.creation.compose.layout.RemoteText as Layout

const val é = "é"
fun values(s: RemoteTextStyle, a: Any?, l: List<F?>) {
    s.copy(fontFamily = return)
    s.copy(fontFamily = throw Exception())
    s.copy(fontFamily = l[0])
    s.copy(fontFamily = (l[0] ?: F.Serif))
    s.copy(fontFamily = l[0] ?: F.Serif)
    s.copy(fontFamily = x@ F.Serif)
    s.copy(fontFamily = x@ (l[0] ?: F.Serif))
    s.copy(fontFamily = if (a == null) null else F.Serif)
    s.copy(fontFamily = when (a) { null -> null; else -> F.Serif })
    s.copy(fontFamily = try { F.Serif } finally { })
    s.copy(fontFamily = a as F?)
    s.copy(fontFamily = l.first()!!)
    s.copy(fontFamily = l.first()?.let { it })
    s.copy(fontFamily = F.Named("a$a"))
    s.copy(fontFamily = @Suppress("a") F.Serif)
    s.copy(fontFamily = @Suppress("a") (F.Serif))
    s.copy(fontFamily = (@Suppress("a") F.Serif))
    s.copy(
        color = null,
        /* c */ fontFamily /* d */ = /* e */ null, // f
    )
    s.copy(null, null, null, null, /* c */ null)
    s.copy(null, null, null, null,
        F.Serif,)
    s .copy (fontFamily=null)
    s
        .copy(fontWeight = null, fontFamily = null)
        .merge(fontFamily = null)
        ?.merge(fontFamily = null)
    s?.copy(fontFamily = null)
    (s).copy(fontFamily = null)
    (s.copy(fontFamily = null))
    "é${s.copy(fontFamily = null)} ${"$é${s.copy(fontFamily = null)}"}"
    """é
      ${s.copy(fontFamily = null)}"""
    val é = 1; s.copy(fontFamily = null); "😀"; s.copy(fontFamily = null)
	s.copy(fontFamily = null);	s.copy(fontFamily = null)
    s.copy(fontFamily = null).also { it.copy(fontFamily = null) }.copy(fontFamily = null)
    RemoteTextStyle(null, null, null, null, null)
    RemoteTextStyle(null, null, null, null, fontFamily = null)
    RemoteTextStyle(fontFamily = null, color = null)
    RemoteTextStyle(null, fontFamily = null, fontWeight = null)
    RemoteTextStyle(
        fontFamily =
            null
    )
    RemoteTextStyle<Int>(fontFamily = null)
    RemoteTextStyle(fontFamily = null) { }
    s.merge(other = s)
    s.copy(fontfamily = null)
    s.copy(fontFamily = null, fontFamily = null)
    with(s) { with(s) { copy(fontFamily = this@with.fontFamily) } }
    s.copy(fontFamily = s.copy(fontFamily = null).fontFamily)
    s::copy
    s.let(RemoteTextStyle::fontFamily)
    @Suppress("WearWidgetCustomFontFamily") s.copy(fontFamily = null)
    @Suppress("WearWidgetCustomFontFamily") val q = s.copy(fontFamily = null)
    //noinspection WearWidgetCustomFontFamily
    s.copy(fontFamily = null)
    s.copy(
        //noinspection WearWidgetCustomFontFamily
        fontFamily = null)
    s.copy(fontFamily = null) //noinspection WearWidgetCustomFontFamily
    s.copy(fontFamily = null)
}
@Composable fun Comp(f: F?) {
    RemoteText("a".rs, fontFamily = f)
    Layout("a".rs, fontFamily = f)
    Layout("a".rs, fontFamily = f, style = LocalRemoteTextStyle.current.copy(fontFamily = f))
    LocalRemoteTextStyle.current.copy(fontFamily = f)
    val s by remember { mutableStateOf(RemoteTextStyle(fontFamily = f)) }
    s.copy(fontFamily = f)
    var t by remember { mutableStateOf<RemoteTextStyle?>(null) }
    t?.copy(fontFamily = f)
    t = t?.copy(fontFamily = f)
    CompositionLocalProvider(LocalRemoteTextStyle provides s.copy(fontFamily = f)) { RemoteText("a".rs, fontFamily = f) }
    androidx.wear.compose.remote.material3.RemoteText("a".rs, fontFamily = f)
    androidx.compose.remote.creation.compose.layout.RemoteText("a".rs, fontFamily = f)
    androidx.compose.remote.creation.compose.text.RemoteTextStyle(fontFamily = f)
}
@Composable fun Inline() = RemoteText("a".rs, fontFamily = null)
