package app.arguments

import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.runtime.Composable
import androidx.wear.compose.remote.material3.RemoteText

object Fonts {
    val body: RemoteFontFamily = RemoteFontFamily.Serif
    val all = listOf(RemoteFontFamily.Serif)
    var style: RemoteTextStyle? = null
}

class Holder(val family: RemoteFontFamily, val next: Holder?) {
    fun RemoteFontFamily.styled() = RemoteTextStyle(fontFamily = this)
    fun own() = RemoteTextStyle(fontFamily = this.family)
}

// The location is the argument, save where the expression has an annotation, which lint skips; an
// elvis has no source element of its own, and is not reported.
fun shapes(family: RemoteFontFamily?, holder: Holder?): List<Any?> = listOf(
    RemoteTextStyle(fontFamily = family ?: RemoteFontFamily.Serif),
    RemoteTextStyle(null, null, null, null, family ?: RemoteFontFamily.Serif),
    RemoteTextStyle(fontFamily = (family ?: RemoteFontFamily.Serif)),
    RemoteTextStyle(fontFamily = label@ family),
    RemoteTextStyle(fontFamily = label@ (family ?: RemoteFontFamily.Serif)),
    RemoteTextStyle(fontFamily = label@ family ?: RemoteFontFamily.Serif),
    RemoteTextStyle(fontFamily = @Suppress("unused") label@ family),
    RemoteTextStyle(fontFamily = @Suppress("unused") (family)),
    RemoteTextStyle(fontFamily = (@Suppress("unused") family)),
    RemoteTextStyle(fontFamily = @Suppress("unused") @Suppress("UNCHECKED_CAST") family),
    RemoteTextStyle(fontFamily = @Suppress("unused") Fonts.body),
    RemoteTextStyle(fontFamily = @Suppress("unused") (family ?: RemoteFontFamily.Serif)),
    RemoteTextStyle(null, null, null, null, @Suppress("unused") family),
    RemoteTextStyle(fontFamily = @[Suppress("unused")] family),
    RemoteTextStyle(
        fontFamily =
            @Suppress("unused")
            family,
    ),
    RemoteTextStyle(fontFamily = Fonts.body),
    RemoteTextStyle(fontFamily = holder?.next?.family),
    RemoteTextStyle(fontFamily = Fonts.all[0]),
    RemoteTextStyle(fontFamily = try { family } catch (e: Exception) { null }),
    RemoteTextStyle(fontFamily = family as? RemoteFontFamily.Named),
    RemoteTextStyle(fontFamily = throw IllegalStateException()),
    RemoteTextStyle(fontFamily = holder!!.next!!.family),
    RemoteTextStyle(fontFamily = holder?.family.also { }),
)

fun returns(family: RemoteFontFamily?): RemoteTextStyle? {
    RemoteTextStyle(fontFamily = return null)
    RemoteTextStyle(fontFamily = family ?: return null)
}

fun smartCast(any: Any): Any = if (any is RemoteTextStyle) any.copy(fontFamily = null) else any

fun receivers(holder: Holder) {
    Fonts.style?.merge(fontFamily = null)
    Fonts.style = Fonts.style?.copy(fontFamily = null)
    holder.apply { family.styled().copy(fontFamily = family) }
    RemoteTextStyle().run { copy(null, null, null, null, Fonts.body) }
    val copy: (RemoteFontFamily) -> Unit = {}
    copy(Fonts.body)
    val factory = ::RemoteTextStyle
    val style by lazy { RemoteTextStyle(fontFamily = null) }
}

class Defaults(val style: RemoteTextStyle = RemoteTextStyle(fontFamily = null)) {
    val lazy get() = style.copy(fontFamily = null)

    init {
        style.merge(fontFamily = null)
    }
}

@Composable
fun Variables(RemoteText: (family: RemoteFontFamily?) -> Unit) {
    RemoteText(null)
}

@Composable
fun Interpolated() {
    RemoteText("${RemoteTextStyle(fontFamily = null)}".rs)
    if (true) RemoteText("unbraced".rs, fontFamily = null) else RemoteText("else".rs, fontFamily = null)
}
