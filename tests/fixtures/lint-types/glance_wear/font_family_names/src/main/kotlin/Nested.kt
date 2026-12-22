package d.nested

import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle

class InDefault(val style: Any = RemoteTextStyle(fontFamily = null)) {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?)
}

open class Takes(val any: Any)

class InSuper : Takes(RemoteTextStyle(fontFamily = null)) {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?)
}

class InSecondary : Takes {
    constructor(a: Any = RemoteTextStyle(fontFamily = null)) : super(RemoteTextStyle(fontFamily = null))
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?)
}

enum class InEntries(val any: Any) {
    A(RemoteTextStyle(fontFamily = null));

    class RemoteTextStyle(val fontFamily: RemoteFontFamily?)
}

class InDelegate(val a: Any) : CharSequence by RemoteTextStyle(fontFamily = null).toString() {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?)
}

open class Library {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?) {
        fun copy(fontFamily: RemoteFontFamily?) = this
        fun merge(fontFamily: RemoteFontFamily?) = this
    }
}

class ThroughValues : Library() {
    private val style = RemoteTextStyle(fontFamily = null)
    private val lazyStyle by lazy { RemoteTextStyle(fontFamily = null) }
    fun a() = style.copy(fontFamily = null)
    fun b() = lazyStyle.copy(fontFamily = null)
    fun c() { val s = RemoteTextStyle(null); s.copy(fontFamily = null); s.merge(fontFamily = null) }
    fun d(s: RemoteTextStyle) = s.copy(fontFamily = null)
    fun e() = listOf(RemoteTextStyle(null)).map { it.copy(fontFamily = null) }
    inner class Deep { fun f() = RemoteTextStyle(null).copy(fontFamily = null) }
    class Static { fun f() = RemoteTextStyle(null).copy(fontFamily = null) }
    private val anonymous = object : Runnable { override fun run() { RemoteTextStyle(null).copy(fontFamily = null) } }
}

data class Theme(val fontFamily: RemoteFontFamily?, val style: RemoteTextStyle) {
    fun copyOf(theme: Theme) = style.run { theme.run { copy(fontFamily = null) } }.copy(fontFamily = null)
    fun merge(fontFamily: RemoteFontFamily?) = this
}

fun RemoteTextStyle.chain(theme: Theme) = theme.run { copy(fontFamily = null) }.merge(fontFamily = null)

fun RemoteTextStyle.chain2(theme: Theme) = theme.let { it.copy(fontFamily = null).merge(fontFamily = null) }
