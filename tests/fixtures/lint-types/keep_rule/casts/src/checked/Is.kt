package checked

import java.lang.reflect.*
interface Plugin
interface Other
class Foo
class Is {
    fun a01(n: String) { if (Class.forName(n).newInstance() is Plugin) println() }
    fun a02(n: String) { if (Class.forName(n).newInstance() !is Plugin) println() }
    fun a03(n: String) { if ((Class.forName(n).newInstance()) is Plugin) println() }
    fun a04(n: String) { when (Class.forName(n).newInstance()) { is Plugin -> println() } }
    fun a05(n: String) { when (val o = Class.forName(n).newInstance()) { is Plugin -> println(o) } }
    fun a06(n: String) { val o = Class.forName(n).newInstance(); when (o) { is Plugin -> println(o) } }
    fun a07(n: String) { val it = Class.forName(n).newInstance(); when (it) { is Plugin -> println(it) } }
    fun a08(n: String) { val o = Class.forName(n).newInstance(); if (o !is Plugin) return }
    fun a09(n: String) { val o = Class.forName(n).newInstance(); if (o is Other) return; o as Plugin }
    fun a10(n: String) { val o = Class.forName(n).newInstance(); o as? Other; o as Plugin }
    fun a11(n: String) { val o = Class.forName(n).newInstance(); run { val o = 1 as Any; o as Plugin } }
    fun a12(n: String, o: Any = Class.forName(n).newInstance()) { o as Plugin }
    fun a13(n: String) { val f = { x: Any -> x as Plugin }; val x = Class.forName(n).newInstance() }
    fun a14(n: String) { var o: Any? = null; o = Class.forName(n).newInstance(); o as Plugin }
    fun a15(n: String) { val o: Any = Class.forName(n).newInstance(); this.o as Plugin }
    val o: Any = Class.forName("a.b.C").newInstance()
    val p = Class.forName("a.b.C").newInstance() as Plugin
    fun a16() { o as Plugin }
    fun a17(n: String) { val o = Class.forName(n).newInstance()!!; o as Plugin }
    fun a18(n: String) { val o = Class.forName(n).newInstance() ?: return; o as Plugin }
    fun a19(n: String) { val o by lazy { Class.forName(n).newInstance() }; o as Plugin }
    fun a20(n: String) { val o = Class.forName(n).newInstance(); listOf(o).map { it as Plugin } }
    fun a21(n: String) { val o = Class.forName(n).newInstance(); (o) as Plugin }
    fun a22(n: String) { val o = Class.forName(n).newInstance(); object : Runnable { override fun run() { o as Plugin } } }
    fun a23(n: String) { val o = Class.forName(n).newInstance(); class L { fun f() { o as Plugin } } }
    fun a24(n: String) { val (a, b) = Class.forName(n).newInstance() as Pair<Any, Any>; a as Plugin }
    fun a25(n: String) { val o = Class.forName(n).newInstance(); val q = o as List<Plugin> }
    fun a26(n: String) { val o = Class.forName(n).newInstance(); val q = o as Any; val r = o as String }
    fun a27(n: String) { val o = Class.forName(n).newInstance(); val q = o as Plugin; val r = o as Any }
    fun a28(n: String) { val o = Class.forName(n).newInstance(); val q = o as Plugin; val r = o as Array<Foo> }
    fun a29(n: String) { val o = Class.forName(n).newInstance(); val q = o as Foo?; }
    fun a30(n: String) { val o = Class.forName(n).newInstance(); val q = o as () -> Unit }
    fun a31(n: String) { val `o` = Class.forName(n).newInstance(); val q = o as Plugin }
    fun a32(n: String) { val c = Class.forName(n); if (c is Plugin) {}; c.newInstance() }
    fun a33(n: String) = Class.forName(n).newInstance().let { it as Plugin }
    fun a34(n: String) = Class.forName(n).newInstance().also { require(it is Plugin) }
    fun a35(n: String) = Class.forName(n).getConstructor().newInstance() is Plugin
    fun a36(n: String) = Class.forName(n).getMethod("a36").invoke(null) is Plugin
    fun a37(n: String) { val r = Class.forName(n).getMethod("a37").invoke(null); if (r is Plugin) {} }
    fun a38(n: String) = Class.forName(n) is Plugin
    fun a39(n: String) = Class.forName(n) is Class<*>
    fun a40(n: String) = Class.forName(n) !is Class<*>
    fun a41() = Foo::class.java.newInstance() is Plugin
    fun a42(k: Class<*>) = k.newInstance() is Plugin
    fun a43(k: Class<*>) = k.newInstance() as Plugin
    fun a44(k: Class<Other>) = k.newInstance() as Plugin
    fun a45(k: Class<Any>) = k.newInstance() as Plugin
    fun a46(k: Class<*>) { val x = k.newInstance(); x as Plugin }
    fun a47(k: Class<*>) { for (o in listOf(k.newInstance())) { o as Plugin } }
    fun a48(n: String): Plugin { return Class.forName(n).newInstance() }
    fun a49(n: String) { use(Class.forName(n).newInstance()) }
    fun use(p: Plugin) {}
    fun a50(n: String) { val p: Plugin = Class.forName(n).newInstance() }
    fun a51(n: String) { val o = Class.forName(n).newInstance() as Other; o as Plugin }
    fun a52(n: String) = lazy { Class.forName(n).newInstance() as Plugin }
    fun a53(n: String) { arrayOf<Any>(1)[0] = Class.forName(n).newInstance() as Plugin }
    fun a54(n: String) { try { Class.forName(n).newInstance() } catch (e: Exception) { e as Plugin } }
    fun a55(n: String) { val o = try { Class.forName(n).newInstance() } catch (e: Exception) { null }; o as Plugin }
    fun a56(n: String) { val o = if (n == "") null else Class.forName(n).newInstance(); o as Plugin }
    fun a57(n: String) { val o = Class.forName(n).newInstance().toString(); o as Plugin }
}
val top = Class.forName("a.b.C").newInstance() is Plugin
