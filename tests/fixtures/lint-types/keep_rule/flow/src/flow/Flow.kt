package flow

import java.lang.reflect.*

class Foo { val p = 1; fun q() {} }
fun use(a: Any?) {}
fun <T> T.my(b: (T) -> Unit): T { b(this); return this }
fun Method.fire(o: Any?) = invoke(o)
fun Method.open(): Method { isAccessible = true; return this }
fun wrap(m: Method): Method = m
class Flow {
    private val c = Foo::class.java
    private var held: Method? = null
    private val held2 by lazy { c.getDeclaredMethod("held2").apply { isAccessible = true } }
    fun a01() { c.getMethod("a01").my { it.invoke(null) } }
    fun a02() { c.getMethod("a02").fire(null) }
    fun a03() { c.getMethod("a03").open().invoke(null) }
    fun a04() { wrap(c.getMethod("a04")).invoke(null) }
    fun a05() { val l = listOf(c.getMethod("a05")); l[0].invoke(null) }
    fun a06() { val l = arrayOf(c.getMethod("a06")); for (m in l) m.invoke(null) }
    fun a07() { val p = Pair(c.getMethod("a07"), 1); p.first.invoke(null) }
    fun a08() { val m = c.getMethod("a08") to 1; m.first.invoke(null) }
    fun a09() { val m = c.getMethod("a09").takeIf { it.isAccessible }; m?.invoke(null) }
    fun a10() { val m = c.getMethod("a10").takeUnless { it.isAccessible } ?: return; m.invoke(null) }
    fun a11() { val m = kotlin.runCatching { c.getMethod("a11") }.getOrElse { return }; m.invoke(null) }
    fun a12() { val m = runCatching { c.getMethod("a12") }.getOrDefault(null); m?.invoke(null) }
    fun a13() { runCatching { c.getMethod("a13") }.onSuccess { it.invoke(null) } }
    fun a14() { runCatching { c.getMethod("a14") }.map { it.invoke(null) } }
    fun a15() { held = held ?: c.getMethod("a15"); held?.invoke(null) }
    fun a16() { if (held == null) held = c.getMethod("a16"); held!!.invoke(null) }
    fun a17() { held = c.getMethod("a17").also { it.isAccessible = true }; held?.invoke(null) }
    fun a18() { val m = held ?: c.getMethod("a18").also { held = it }; m.invoke(null) }
    fun a19() { val m: Method? = try { c.getMethod("a19") } catch (e: Exception) { e.printStackTrace(); null }; if (m != null) m.invoke(null) }
    fun a20(b: Boolean) { val m = when { b -> c.getMethod("a20") else -> c.getMethod("a20b") }; m.invoke(null) }
    fun a21(b: Boolean) { val m = if (b) { println(); c.getMethod("a21") } else null; m?.invoke(null) }
    fun a22() { val m = run { c.getMethod("a22") }; m.invoke(null) }
    fun a23() { val m = with(c) { getMethod("a23") }; m.invoke(null) }
    fun a24() { val m = c.run { getMethod("a24") }; m.invoke(null) }
    fun a25() { val m = c.let { it.getMethod("a25") }; m.invoke(null) }
    fun a26() { val m = synchronized(this) { c.getMethod("a26") }; m.invoke(null) }
    fun a27() { val f = { c.getMethod("a27") }; f().invoke(null) }
    fun a28() { fun g() = c.getMethod("a28"); g().invoke(null) }
    fun a29() { var m: Method? = null; try { m = c.getMethod("a29") } catch (e: Exception) { }; m?.invoke(null) }
    fun a30() { var m: Method? = null; for (n in listOf("a")) { m = c.getMethod("a30") }; m!!.invoke(null) }
    fun a31() { val m = c.getMethod("a31"); val r = m.invoke(null) as String; val f = c.getField("a31f"); f.get(null) }
    fun a32() { val m = c.getMethod("a32"); val m2 = c.getMethod("a32b"); m.invoke(m2.invoke(null)) }
    fun a33() { val m = c.getMethod("a33"); c.getMethod("a33b", m.returnType).invoke(null) }
    fun a34() { val m = c.getMethod("a34"); Proxy.getInvocationHandler(m).invoke(null, m, null) }
    fun a35() { val m = c.getMethod("a35"); val m2 = m; m2.isAccessible = true; m2.invoke(null) }
    fun a36() { listOf("a", "b").map { c.getMethod(it) }.forEach { it.invoke(null) } }
    fun a37() { listOf("a", "b").map { c.getMethod("a37") }.forEach { it.invoke(null) } }
    fun a38() { (c.getMethod("a38") as Method).invoke(null) }
    fun a39() { (c.getMethod("a39") as Method?)?.invoke(null) }
    fun a40() { c.getMethod("a40").invoke(null).let { use(it) } }
    fun a41() { c.getMethod("a41").run { isAccessible = true; this }.invoke(null) }
    fun a42() { c.getMethod("a42").run { isAccessible = true; this.invoke(null) } }
    fun a43() { with(c.getMethod("a43")) { isAccessible = true; invoke(null) } }
    fun a44() { val m = c.getMethod("a44"); m.apply { isAccessible = true }; m.apply { invoke(null) } }
    fun a45() { val ms = c.methods; ms[0].invoke(null) }
    fun a46() { val ms = c.methods; for (m in ms) if (m.name == "a46") m.invoke(null) }
    fun a47() { c.methods.filter { it.name == "a47" }.forEach { it.invoke(null) } }
    fun a48() { c.methods.find { it.name == "a48" }?.apply { isAccessible = true }?.invoke(null) }
    fun a49() { val m = c.methods.find { it.name == "a49" } ?: c.methods.find { it.name == "a49b" }; m?.invoke(null) }
    fun a50() { c.methods.first { it.name == "a50" && it.parameterCount == 0 }.invoke(null) }
    fun a51() { c.methods.first { m -> m.name == "a51" }.also { held = it } }
    fun a52() { val m = c.methods.first { it.name == "a52" }; m(null) }
    fun a53() { c.methods.first().invoke(null) }
    fun a54() { c.methods.first { it.name == "a54" }.name }
    fun a55() { c.methods.first({ it.name == "a55" }) }
    fun a56() { c.methods.toList().first { it.name == "a56" }.invoke(null) }
    fun a57() { c.methods.asSequence().find { it.name == "a57" }?.invoke(null) }
    fun a58() { c.methods.first(fun(m): Boolean { return m.name == "a58" }) }
    fun a59() { c.methods.first(predicate = { it.name == "a59" }) }
    fun a60() { c.methods.firstNotNullOf { it.invoke(null) } }
    fun a61() { c.methods.sortedBy { it.name }.first { it.name == "a61" } }
    fun a62() { c.methods.single { return@single it.name == "a62" } }
    fun a63() { c.methods.first { it.name != "a63" } }
    fun a64() { c.methods.first { !(it.name == "a64") } }
    fun a65() { c.methods.first { (it.name == "a65") } }
    fun a66() { c.constructors.first { it.parameterCount == 1 }.newInstance(1) }
    fun a67() { c.constructors.first { it.name == "a67" }.newInstance(1) }
    fun a68() { c.declaredFields.first { it.name == "a68" }.apply { isAccessible = true }.get(null) }
    fun a69() { c.declaredFields.find { it.type == Int::class.java }?.get(null) }
    fun a70() { c.declaredFields.map { it.get(null) } }
    fun a71() { c.declaredFields.associate { it.name to it.get(null) } }
    fun a72() { c.declaredFields.firstOrNull()?.get(null) }
    fun a73() { val f = c.getDeclaredField("a73").apply { isAccessible = true }; val v = f[this]; use(v) }
    fun a74() { val f = c.getDeclaredField("a74"); val v = f.get(this) as? List<*>; use(v) }
    fun a75() { val f = c.getDeclaredField("a75"); f.isAccessible = true; f.set(this, f.get(this)) }
    fun a76() { val f = c.getDeclaredField("a76"); f.getLong(this) + f.getInt(this) }
    fun a77() { val f = c.getField("a77"); val m = c.getMethod("a77m"); m.invoke(f.get(null)) }
    fun a78() { c.getDeclaredField("a78").let { it.isAccessible = true; it.get(null) } }
    fun a79() { c.getDeclaredField("a79").also { it.isAccessible = true }.let { f -> f.get(null) } }
    fun a80() { c.getDeclaredField("a80").run { isAccessible = true; get(null) as String } }
    fun a81() { held2.invoke(null) }
    fun a82() = c.getMethod("a82").let(::use)
    fun a83() = c.getMethod("a83").let(Method::getName)
    fun a84() = try { c.getMethod("a84").invoke(null) as Boolean } catch (e: NoSuchMethodException) { false }
    fun a85(): Any? { return c.getMethod("a85").invoke(null) ?: c.getMethod("a85b").invoke(null) }
    fun a86() { val (m, n) = c.getMethod("a86") to c.getMethod("a86b"); m.invoke(null); n.invoke(null) }
    fun a87() { val m = c.getMethod("a87"); Thread { m.invoke(null) }.start() }
    fun a88() { val m = c.getMethod("a88"); lazy { m.invoke(null) }.value }
    fun a89() { val args = arrayOf<Class<*>>(String::class.java); val m = c.getMethod("a89", *args); m.invoke(null, "x") }
    fun a90() { val m = c.getMethod("a90", String::class.java, Int::class.javaPrimitiveType); m.invoke(null, "x", 1) }
    fun a91() { val m = c.getMethod("a91", Array<String>::class.java); m.invoke(null, arrayOf("x")) }
    fun a92() { val m = c.getMethod("a92"); do { m.invoke(null) } while (false) }
    fun a93() { val m = c.getMethod("a93"); if (m.invoke(null) == true) return }
    fun a94() { val m = c.getMethod("a94"); return use(m.invoke(null)) }
    fun a95() { val m = c.getMethod("a95"); "${m.invoke(null)}" }
    fun a96() { val m = c.getMethod("a96"); arrayOf(m.invoke(null))[0] }
    fun a97() { c.getMethod("a97").let { m -> m.let { it.invoke(null) } } }
    fun a98() { c.getMethod("a98")::invoke }
    fun a99() { val m = c.getMethod("a99"); val i = m::invoke; use(i) }
}
