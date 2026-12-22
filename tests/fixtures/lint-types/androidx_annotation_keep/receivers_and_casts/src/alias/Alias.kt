package alias

import common.*

// `is` on another name of a value, or on what is read from it.
class Alias {
    fun b01(b: Base) { var o: Base? = b; val v = o; if (v is Foo) o.javaClass.getMethod("b01"); o = null }
    fun b02(o: Named) { val v = o; if (v is Foo) { o.javaClass.getMethod("b02"); v.javaClass.getMethod("b02b") } }
    fun b03(t: Tok) { when (t.any) { is Foo -> t.any.javaClass.getMethod("b03"); is Bar -> t.any.javaClass.getMethod("b03b") } }
    fun b04(t: Tok) { t.any.javaClass.getMethod("b04") }
    fun b05(o: Base) { val v = o; v.javaClass.getMethod("b05"); o.javaClass.getMethod("b05b") }
    fun b06(o: Base) { when (o) { is Foo -> o.javaClass.getMethod("b06"); else -> o.javaClass.getMethod("b06b") } }
    // A cast in the expression itself.
    fun b07(o: Base, z: Boolean) { ((o as? Foo ?: return).takeIf { z } ?: pick(Foo(), o)).javaClass.getMethod("b07") }
    fun b08(o: Any?) { (o as? Foo)?.run { javaClass.getMethod("b08") } }
    fun <T> pick(a: T, b: T): T = a
}
