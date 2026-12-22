package q.nested

import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle

class X {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?) { fun copy(fontFamily: RemoteFontFamily?) = this }
    val s = RemoteTextStyle(null)
    fun f() = s.copy(fontFamily = null)
    fun g() = this.s.copy(fontFamily = null)
}

class Y {
    val s = RemoteTextStyle(null)
    fun f() = s.copy(fontFamily = null)
    companion object {
        class RemoteTextStyle(val fontFamily: RemoteFontFamily?) { fun copy(fontFamily: RemoteFontFamily?) = this }
        val t = RemoteTextStyle(null)
        fun h() = t.copy(fontFamily = null)
    }
}

object Outer {
    class RemoteTextStyle(val fontFamily: RemoteFontFamily?) { fun copy(fontFamily: RemoteFontFamily?) = this }
    class Inner { val s = RemoteTextStyle(null); fun f() = s.copy(fontFamily = null) }
}

fun outside() {
    X().s.copy(fontFamily = null)
    Y().s.copy(fontFamily = null)
    Y.t.copy(fontFamily = null)
    Outer.Inner().s.copy(fontFamily = null)
}

class Fact { operator fun invoke(fontFamily: String) = 1; operator fun invoke(fontFamily: Int) = 1 }
val RemoteTextStyle.copy: Fact get() = Fact()

fun props(style: RemoteTextStyle) {
    style.copy(fontFamily = "a")
    style.copy(fontFamily = 1)
    style.copy(fontFamily = null)
    style.run { copy(fontFamily = "a") }
    style.run { copy(fontFamily = 1) }
}

fun String.merge(fontFamily: Any?) = 1

fun outer(style: RemoteTextStyle) {
    style.run { "".run { merge(fontFamily = null) } }
    "".run { style.run { merge(fontFamily = null) } }
    style.apply { "a".let { merge(fontFamily = null) } }
}

class MemberExt {
    fun String.copy(fontFamily: Any?) = 1
    val Int.copy: Fact get() = Fact()
    fun x(style: RemoteTextStyle) = style.run { "".run { copy(fontFamily = null) } }
    fun y(style: RemoteTextStyle) = style.run { 1.run { copy(fontFamily = null) } }
    operator fun RemoteTextStyle.Companion.invoke(fontFamily: String) = 1
    fun z() = RemoteTextStyle(fontFamily = "a")
}

fun localInvoke() {
    operator fun RemoteTextStyle.Companion.invoke(fontFamily: String) = 1
    RemoteTextStyle(fontFamily = "a")
}

interface Ctx { operator fun RemoteTextStyle.Companion.invoke(fontFamily: Boolean) = 1 }
fun Ctx.go() = RemoteTextStyle(fontFamily = true)
fun go(c: Ctx) = with(c) { RemoteTextStyle(fontFamily = true) }
