package ctor
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import base.Other

class Sub { val style = Other(); val plain = Other() }
class K(val style: RemoteTextStyle, plain: RemoteTextStyle, sub: Sub) {
    init {
        style.copy(fontFamily = null)
        plain.copy(fontFamily = null)
        sub.run { style.copy(fontFamily = null) }
        sub.run { plain.copy(fontFamily = null) }
        with(sub) { listOf(1).forEach { style.copy(fontFamily = null); plain.copy(fontFamily = null) } }
        val f = fun Sub.() { style.copy(fontFamily = null) }
        fun Sub.g() { style.copy(fontFamily = null) }
        val h: Sub.() -> Unit = { style.copy(fontFamily = null) }
        val i = fun Sub.() { plain.copy(fontFamily = null) }
        object { val style = Other(); fun j() = style.copy(fontFamily = null) }
        object { val plain = Other(); fun j() = plain.copy(fontFamily = null) }
        class L { val style = Other(); fun j() = style.copy(fontFamily = null) }
        class M { val plain = Other(); fun j() = plain.copy(fontFamily = null) }
        run { style.copy(fontFamily = null); plain.copy(fontFamily = null) }
    }
    val a = sub.run { style.copy(fontFamily = null) }
    val b = sub.run { plain.copy(fontFamily = null) }
    val c = style.copy(fontFamily = null)
    val d by lazy { sub.run { style.copy(fontFamily = null) } }
    fun e(sub: Sub) = sub.run { style.copy(fontFamily = null) }
}
fun locals(style: RemoteTextStyle, sub: Sub) {
    sub.run { style.copy(fontFamily = null) }
    val f = fun Sub.() { style.copy(fontFamily = null) }
    fun Sub.g() { style.copy(fontFamily = null) }
    val h: Sub.() -> Unit = { style.copy(fontFamily = null) }
    object { val style = Other(); fun j() = style.copy(fontFamily = null) }
    class L { val style = Other(); fun j() = style.copy(fontFamily = null) }
}
class SubCopy { fun copy(fontFamily: Any?) = 1; fun merge(fontFamily: Any?) = 1 }
class O(val style: RemoteTextStyle) { init { SubCopy().run { style.copy(fontFamily = null) } } }
fun around(style: Other, plain: RemoteTextStyle) {
    val second = Other()
    class L(val style: RemoteTextStyle, val plain: Other, val second: RemoteTextStyle) {
        val a = style.copy(fontFamily = null)
        init { style.copy(fontFamily = null); plain.copy(fontFamily = null); second.copy(fontFamily = null); listOf(style).forEach { it.copy(fontFamily = null) } }
        fun f() { style.copy(fontFamily = null); plain.copy(fontFamily = null); second.copy(fontFamily = null) }
    }
}
