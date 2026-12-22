package r.dsl

import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle

@DslMarker annotation class Dsl

@Dsl class Builder {
    var style: RemoteTextStyle = RemoteTextStyle(fontFamily = null)
    fun style(block: RemoteTextStyle.() -> RemoteTextStyle) { style = style.block() }
    fun inner(block: Inner.() -> Unit) {}
    fun merge(fontFamily: RemoteFontFamily?) {}
}

@Dsl class Inner { fun other() {} }

fun build(block: Builder.() -> Unit) = Builder().apply(block)

val built = build {
    style { copy(fontFamily = null) }
    style = style.copy(fontFamily = null)
    style { merge(fontFamily = null) }
    merge(fontFamily = null)
    inner { this@build.merge(fontFamily = null) }
    inner { merge(fontFamily = null) }
    style { this@build.merge(fontFamily = null); this }
}

interface Styler { fun RemoteTextStyle.restyle(): RemoteTextStyle }

val styler = object : Styler { override fun RemoteTextStyle.restyle() = copy(fontFamily = null) }
val sam = Runnable { RemoteTextStyle(fontFamily = null) }
val anonymousFun = fun RemoteTextStyle.(): RemoteTextStyle { return copy(fontFamily = null) }
val anonymousFun2 = fun(style: RemoteTextStyle) = style.copy(fontFamily = null)

abstract class Themed<S : RemoteTextStyle> {
    abstract val style: S
    open fun big() = style.copy(fontFamily = null)
}
class Impl : Themed<RemoteTextStyle>() {
    override val style = RemoteTextStyle(fontFamily = null)
    override fun big() = super.big().copy(fontFamily = null)
}
class Delegated(private val s: Lazy<RemoteTextStyle>, map: MutableMap<String, RemoteTextStyle>) {
    val style by s
    val mapped: RemoteTextStyle by map
    val x = style.copy(fontFamily = null)
    val y = mapped.merge(fontFamily = null)
}
infix fun RemoteTextStyle.or(o: RemoteTextStyle) = this
operator fun RemoteTextStyle.plus(o: RemoteTextStyle) = merge(o)
val ops = (RemoteTextStyle(fontFamily = null) or RemoteTextStyle(fontFamily = null) + RemoteTextStyle(fontFamily = null)).copy(fontFamily = null)
