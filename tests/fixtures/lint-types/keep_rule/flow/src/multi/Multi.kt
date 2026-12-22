package multi

import java.lang.reflect.*
class Foo
class Multi {
    private val c = Foo::class.java
    fun a01() { c.getMethod("a01").invoke(null); c.getMethod("a01").invoke(null) }
    fun a02() { val m = c.getMethod("a02"); m.invoke(null); m.invoke(null) }
    fun a03(b: Boolean) { val m = if (b) c.getMethod("a03") else c.getMethod("a03b"); m.invoke(null) }
    fun a04() { var m = c.getMethod("a04"); m.invoke(null); m = c.getMethod("a04b"); m.invoke(null) }
    fun a05() { val f = c.getField("a05"); val x = f.get(null); f.set(null, x); f.getInt(null) }
    fun a06() { val f = c.getField("a06"); f.setInt(null, 1) }
    fun a07() { val f = c.getField("a07"); f[null] }
    fun a08() { val f = c.getField("a08"); f[null] = 1 }
    fun a09() { val k = c.getConstructor(); k.newInstance(); k.newInstance() }
    fun a10() { val m = c.getMethod("a10"); println(m); println(m.name) }
    fun a11(): Method { return c.getMethod("a11") }
    fun a12() = c.getMethod("a12")
    fun a13(): Method { val m = c.getMethod("a13"); return m }
    fun a14() { val m = c.getMethod("a14"); listOf(m).forEach { it.invoke(null) } }
    fun a15() { val m = c.getMethod("a15"); listOf(1).forEach { m.invoke(it) } }
    fun a16() { val m = c.getMethod("a16"); val r = Runnable { m.invoke(null) }; r.run() }
    fun a17() { val m = c.getMethod("a17"); object : Runnable { override fun run() { m.invoke(null) } } }
    fun a18() { val m = c.getMethod("a18"); fun g() = m.invoke(null); g() }
    fun a19() { val m = c.getMethod("a19"); try { m.invoke(null) } finally { m.invoke(1) } }
    fun a20() { val m = c.getMethod("a20"); use(m::invoke); m.invoke(null) }
    fun use(a: Any) {}
    fun a21() { val o = Foo(); val m = o.javaClass.getMethod("a21"); m.invoke(o, *arrayOf(1)) }
    fun a22() { val s = c.getDeclaredMethod("a22"); AccessibleObject.setAccessible(arrayOf(s), true); s.invoke(null) }
    fun a23() { val s = c.getDeclaredMethod("a23"); s.setAccessible(true); s.invoke(null) }
    fun a24() { c.getDeclaredMethod("a24").setAccessible(true) }
    fun a25() { val s = c.getDeclaredMethod("a25"); s.trySetAccessible(); s.invoke(null) }
    fun a26() { val s = c.getDeclaredMethod("a26"); val m = MethodHandle.unreflect(s); s.invoke(null) }
    object MethodHandle { fun unreflect(m: Method) = m }
    fun a27() { val s = c.getDeclaredMethod("a27").apply { isAccessible = true; name }; s?.invoke(null) }
    fun a28() { val s = c.getDeclaredMethod("a28").apply { invoke(null) }; s.invoke(null) }
    fun a29() { c.getDeclaredMethod("a29").apply { isAccessible = true }.apply { invoke(null) }.invoke(1) }
    fun a30() { c.getDeclaredMethod("a30").let { it }.invoke(null) }
    fun a31() { c.getDeclaredMethod("a31").let { m -> m.isAccessible = true; m }.invoke(null) }
    fun a32() { c.getDeclaredMethod("a32").let { m -> Pair(m, 1) }.first.invoke(null) }
    fun a33(b: Boolean) { val m = c.getDeclaredMethod("a33"); val n = if (b) m else null; n?.invoke(null) }
    fun a34(b: Boolean) { val m = c.getDeclaredMethod("a34"); val n = when { b -> m; else -> null }; n?.invoke(null) }
    fun a35() { val m = c.getDeclaredMethod("a35"); val n = m ?: return; n.invoke(null) }
    fun a36() { val m = c.getDeclaredMethod("a36"); val n = m!!; n.invoke(null) }
    fun a37() { val m = c.getDeclaredMethod("a37"); val n = m as Method; n.invoke(null) }
    fun a38() { val m = c.getDeclaredMethod("a38"); val n = (m); n.invoke(null) }
    fun a39() { val m = c.getDeclaredMethod("a39"); val (x, y) = m to 1; x.invoke(null) }
    fun a40() { val m = c.getDeclaredMethod("a40"); val x = arrayOf(m)[0]; x.invoke(null) }
    fun a41() { val m = c.getDeclaredMethod("a41"); val x = m.also { it.invoke(null) }; }
    fun a42() { val m: Any = c.getDeclaredMethod("a42"); (m as Method).invoke(null) }
    fun a43() { val m: Any = c.getDeclaredMethod("a43"); if (m is Method) m.invoke(null) }
    var fld: Method? = null
    fun a44() { fld = c.getDeclaredMethod("a44"); fld!!.invoke(null) }
    fun a45() { this.fld = c.getDeclaredMethod("a45"); this.fld!!.invoke(null) }
    fun a46() { this.fld = c.getDeclaredMethod("a46"); fld?.invoke(null) }
    fun a47(o: Multi) { o.fld = c.getDeclaredMethod("a47"); fld?.invoke(null) }
    fun a48() { val m by lazy { c.getMethod("a48") }; m.invoke(null) }
    fun a49() { val s = "a49"; val m = c.getMethod(s); m.invoke(s) }
    fun a50(s: String) { val m = c.getMethod(s); m.invoke(s) }
    fun a51(s: String?) { val m = c.getMethod(s ?: "a51"); m.invoke(s) }
    fun a52(s: String) { val m = c.getMethod("get" + s); m.invoke(s) }
    fun a53(s: String) { val m = c.getMethod("get${s}"); m.invoke(s) }
    fun a54(s: String) { val m = c.getMethod("a54".trim()); m.invoke(s) }
    fun a55(s: String) { val m = c.getMethod("a55".toString()); m.invoke(s) }
    fun a56(s: String) { val m = c.getMethod("""
        a56
    """.trimIndent()); m.invoke(s) }
}
