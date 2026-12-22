package missed

import missing.lib.Known
import missing.lib.Missing
import missing.lib.CONST
import missing.lib.wrap
import java.lang.reflect.*
class Foo
open class Mid : Missing()
class Sub : Mid() {
    fun a01() { javaClass.getMethod("a01") }
    fun a02() { this.javaClass.getMethod("a02") }
    fun a03() { this::class.java.getMethod("a03") }
    fun a04() { Class.forName("a.b.A04") }
    fun a05() { Sub::class.java.getMethod("a05").invoke(null) }
    fun a06() { clazz.getMethod("a06") }
    fun a07() { getMethod("a07") }
    fun a08() { forName("a.b.A08") }
    fun a09() { loadClass("a.b.A09").getMethod("a09") }
    fun a10() { val m = Foo::class.java.getMethod("a10"); invoke(m) }
}
class M {
    private val c = Foo::class.java
    fun b01() { Class.forName(CONST) }
    fun b02() { Class.forName(Known.NAME) }
    fun b03() { Class.forName("a" + CONST) }
    fun b04() { Class.forName("a.$CONST") }
    fun b05() { c.getMethod(CONST) }
    fun b06() { c.getMethod(Known.NAME).invoke(null) }
    fun b07() { wrap { Class.forName("a.b.B07") } }
    fun b08() { wrap { c.getMethod("b08").invoke(null) } }
    fun b09() { val m = c.getMethod("b09"); wrap(m) }
    fun b10() { val m = c.getMethod("b10"); wrap(m).invoke(null) }
    fun b11() { val m = c.getMethod("b11"); m.wrap(1); m.invoke(null) }
    fun b12() { val m = c.getMethod("b12").wrap(); m.invoke(null) }
    fun b13() { c.getMethod("b13").wrap().invoke(null) }
    fun b14() { val m = c.getMethod("b14"); wrap { m.invoke(null) } }
    fun b15() { val m = wrap { c.getMethod("b15") }; m.invoke(null) }
    fun b16() { val m = wrap(c.getMethod("b16")); m.invoke(null) }
    fun b17(k: Known) { k.clazz.getMethod("b17") }
    fun b18(k: Known) { k.javaClass.getMethod("b18") }
    fun b19(k: Known) { k::class.java.getMethod("b19") }
    fun b20() { Known::class.java.getMethod("b20") }
    fun b21(k: Known) { Class.forName(k.name) }
    fun b22(k: Known) { Class.forName(k.name).getMethod(k.name).invoke(k) }
    fun b23() { val x = Known.make(); val m = c.getMethod("b23"); m.invoke(x) }
    fun b24() { c.getMethod("b24", Known::class.java).invoke(null) }
    fun b25() { c.getMethod("b25").invoke(null) as Known }
    fun b26(n: String) { Class.forName(n) as Class<Known> }
    fun b27(n: String) { Class.forName(n).asSubclass(Known::class.java) }
    fun b28(n: String) { Class.forName(n).newInstance() as Known }
    fun b29(n: String) { val c = Class.forName(n) as Class<out Known>; c.newInstance() }
    fun b30() { c.methods.wrap { it.name == "b30" } }
    fun b31() { c.methods.first { it.name == CONST }.invoke(null) }
    fun b32() { c.methods.first { it.name == Known.NAME }.invoke(null) }
    fun b33() { c.methods.first { it.wrap() == "x" }.invoke(null) }
    fun b34() { c.methods.first { wrap(it) == "x" }.invoke(null) }
    fun b35() { val m: Known = c.getMethod("b35"); m.invoke(null) }
    fun b36() { if (CONST == "x") Class.forName("a.b.B36") }
    fun b37() { Class.forName(if (CONST == "x") "a.b.B37" else "a.b.B37b") }
    fun b38() { Class.forName(CONST ?: "a.b.B38") }
    @Known fun b39() { Class.forName("a.b.B39") }
    @Known.Sub("x") fun b40() { c.getMethod("b40").invoke(null) }
    fun b41() = Known.run { Class.forName("a.b.B41") }
    fun b42() = object : Known() { val x = Class.forName("a.b.B42"); override fun f() { Class.forName("a.b.B42f") } }
    fun b43() { val (a, b) = Known.pair(); a.getMethod("b43") }
    fun b44() { for (a in Known.list()) a.getMethod("b44") }
    fun b45() { Known.list().forEach { it.getMethod("b45").invoke(null) } }
    fun b46() { c.getMethod("b46").apply { wrap() }.invoke(null) }
    fun b47() { c.getMethod("b47").also(::wrap).invoke(null) }
    val b48 by wrap { Class.forName("a.b.B48") }
    val b49 = wrap { Class.forName("a.b.B49") }
    fun b50() { with(Known) { val m = c.getMethod("b50"); m.invoke(null) } }
    fun b51() { Known.apply { getMethod("b51") } }
    fun b52() { val r = c.getMethod("b52").invoke(null).wrap(); }
    fun b53() { val c = Known.k; c.getMethod("b53"); }
    fun b54() { val c: Class<*> = Known.k; c.getMethod("b54"); }
    fun b55() { val c: Class<Foo> = Known.k; c.getMethod("b55"); }
    fun b56() { val c: Class<Foo> = wrap(); c.newInstance() }
    fun b57() { var c: Class<Foo>? = null; c = Known.k; c!!.newInstance() }
    fun b58(): Known { return Class.forName("a.b.B58").newInstance() }
    fun b59(k: Class<Known.Sub>) { k.getMethod("b59") }
    fun <T : Known> b60(k: Class<T>) { k.getMethod("b60"); k.newInstance() }
    inline fun <reified T : Known> b61() { T::class.java.getMethod("b61") }
}
