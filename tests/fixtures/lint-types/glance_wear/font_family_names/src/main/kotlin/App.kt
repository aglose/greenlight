package w

import android.content.Context
import android.widget.TextView
import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.remote.creation.compose.state.*
import androidx.compose.remote.creation.compose.text.*
import androidx.compose.runtime.*
import androidx.wear.compose.remote.material3.*
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily

// Two star imports bring a RemoteText each: ambiguous, or the nearest by its parameters.
@Composable
fun Ambiguous(family: RemoteFontFamily?) {
    RemoteText("a".rs, fontFamily = family)
    RemoteText("a".rs, null, fontFamily = family)
    RemoteText(text = "a".rs, fontFamily = family, fontVariationSettings = null)
    RemoteText(text = "a".rs, style = RemoteTextStyle.Default, fontFamily = family)
}

open class Theme(open val body: RemoteTextStyle = RemoteTextStyle(color = null), val title: RemoteTextStyle = body.copy(fontFamily = null)) {
    protected fun copy(body: RemoteTextStyle = this.body, fontFamily: RemoteFontFamily? = null) = Theme(body.copy(fontFamily = fontFamily))
    fun dark() = copy(fontFamily = null)
    fun darker() = body.run { copy(fontFamily = null) }
    fun darkest() = with(body) { this@Theme.copy(fontFamily = null) }
    inner class Local { fun x() = copy(fontFamily = null) }
}

class Dark(override val body: RemoteTextStyle) : Theme(body) {
    fun night() = copy(fontFamily = null)
    fun inner() = body.apply { night(); copy(fontFamily = null) }
}

fun compose(style: TextStyle, remote: RemoteTextStyle) {
    style.copy(fontFamily = FontFamily.Serif)
    with(style) { copy(fontFamily = FontFamily.Serif) }
    with(remote) { with(style) { copy(fontFamily = FontFamily.Serif) } }
    with(style) { with(remote) { copy(fontFamily = RemoteFontFamily.Serif) } }
    with(style) { with(remote) { copy(fontFamily = FontFamily.Serif) } }
    with(remote) { with(style) { copy(fontFamily = RemoteFontFamily.Serif) } }
    with(remote) { with(style) { copy(fontFamily = null) } }
    with(remote) { style.run { merge(fontFamily = null) } }
    with(style) { remote.run { merge(fontFamily = null) } }
}

fun <T> T.also2(b: T.() -> Unit): T { b(); return this }
fun <T, R> T.into(b: (T) -> R): R = b(this)
inline fun <reified T> make(): T = TODO()

fun generic(style: RemoteTextStyle, map: Map<String, RemoteTextStyle?>, any: Any?) {
    style.also2 { copy(fontFamily = null) }
    style.into { it.copy(fontFamily = null) }
    style.into { it to 1 }.first.copy(fontFamily = null)
    make<RemoteTextStyle>().copy(fontFamily = null)
    val m: RemoteTextStyle = make(); m.copy(fontFamily = null)
    map["a"]!!.copy(fontFamily = null)
    map.values.filterNotNull().first().copy(fontFamily = null)
    if (any is RemoteTextStyle && any.copy(fontFamily = null) != null) any.copy(fontFamily = null)
    if (any !is RemoteTextStyle) return
    any.copy(fontFamily = null)
    val (x, y) = style to TextStyle()
    x.copy(fontFamily = null)
    y.copy(fontFamily = null)
    var v: Any = style
    v = TextStyle()
    v.copy(fontFamily = null)
    v = style
    v.copy(fontFamily = null)
    listOf(style).associateWith { it.copy(fontFamily = null) }.mapValues { (k, w) -> k.copy(fontFamily = w.fontFamily) }
    arrayOf(style)[0].copy(fontFamily = null)
    sequence { yield(style.copy(fontFamily = null)) }.first().copy(fontFamily = null)
    (style as Any).toString().let { style }.copy(fontFamily = null)
    (if (any == null) style else TextStyle()).toString()
    (if (any == null) style else style).copy(fontFamily = null)
    when { true -> style; else -> RemoteTextStyle.Default }.copy(fontFamily = null)
    style.takeIf { it.fontFamily == null }?.copy(fontFamily = null)
    runCatching { style }.getOrNull()?.copy(fontFamily = null)
    try { style } finally { }.copy(fontFamily = null)
}

object style { fun copy(fontFamily: RemoteFontFamily?) = 1; fun merge(fontFamily: RemoteFontFamily?) = 1 }
fun useObject() { style.copy(fontFamily = null); style.merge(null) }

typealias RTS = RemoteTextStyle
typealias Maker = (RemoteFontFamily?) -> RemoteTextStyle
val maker: Maker = { RTS(fontFamily = it) }
fun callMaker() = maker(null).copy(null, fontFamily = null)

class ViewHolder(context: Context) : TextView(context) {
    var remote = RemoteTextStyle(fontFamily = null)
        private set
    fun copy(fontFamily: RemoteFontFamily?) { remote = remote.copy(fontFamily = fontFamily); this.copy(fontFamily) ; copy(fontFamily = fontFamily) }
    init { remote.run { copy(fontFamily = null) }; apply { copy(fontFamily = null) } }
    companion object { fun merge(fontFamily: RemoteFontFamily?) = 1 }
    fun m() = merge(fontFamily = null)
    fun m2() = remote.run { merge(fontFamily = null) }
}

fun rendered() = """
    RemoteText("x".rs, fontFamily = null)
""".trimIndent() /* RemoteTextStyle(fontFamily = null) */ // RemoteTextStyle(fontFamily = null)

/** [RemoteTextStyle] RemoteTextStyle(fontFamily = null) */
@Suppress("unused") private val kdoc = 1

private val `RemoteTextStyle quoted` = `RemoteTextStyle`(`fontFamily` = null).`copy`(fontFamily = null)
