package ext

import java.lang.reflect.Method
class Foo
fun <T> Class<T>.getMethod(name: String): Int = 1
fun Class<*>.forName(name: String) = this
fun Class<*>.getMethodSafe(name: String): Method? = try { getMethod(name, String::class.java) } catch (e: Exception) { null }
fun Method.invoke(): Any? = null
operator fun Method.get(i: Int) = i
fun java.lang.reflect.Field.get() = 1
fun java.lang.reflect.Constructor<*>.newInstance(s: String, i: Int, l: Long) = 1
fun Array<Method>.first(s: String) = this[0]
fun Array<Method>.find(b: (Method) -> Boolean) = this[0]
class Ext {
    private val c = Foo::class.java
    fun a01() { c.getMethod("a01") }
    fun a02() { c.getMethod("a02").invoke(null) }
    fun a03() { c.getMethodSafe("a03")?.invoke(null) }
    fun a04() { val m = c.getDeclaredMethod("a04"); m.invoke() }
    fun a05() { val m = c.getDeclaredMethod("a05"); m[1] }
    fun a06() { val m = c.getDeclaredField("a06"); m.get() }
    fun a07() { c.methods.first("a07") }
    fun a08() { c.methods.find { it.name == "a08" } }
    fun a09() { c.forName("a.b.A09") }
    fun a10() { with(c) { forName("a.b.A10") } }
    fun a11() { val m = c.getDeclaredMethod("a11"); m.invoke(m) }
    fun a12() { val invoke = { x: Any? -> 1 }; val m = c.getDeclaredMethod("a12"); invoke(m) }
    fun a13() { val m = c.getDeclaredMethod("a13"); fun invoke(x: Any?) = 1; invoke(m) }
    fun a14() { c.getDeclaredMethod("a14").let { x -> x.let(::println) } }
    fun a15() { fun getMethod(s: String) = 1; Class.forName("a.b.A15"); getMethod("x") }
    fun a16() { fun forName(s: String) = 1; forName("a.b.A16") }
    fun a17() { val getMethod = { s: String -> 1 }; Class.forName("a.b.A17"); getMethod("x") }
    fun a18() { val c = object { fun getMethod(s: String) = 1 }; c.getMethod("a18") }
    fun a19() { Class.forName("a.b.A19").simpleName; "x".let { Class.forName("a.b.A19b") } }
    fun forName(s: String) = s
    fun a20() { forName("a.b.A20") }
    fun a21() { with(Foo::class.java) { forName("a.b.A21") } }
}
class MyLoader(p: ClassLoader) : ClassLoader(p) {
    override fun findClass(name: String): Class<*> { val b = ByteArray(1); return defineClass(name, b, 0, 1) }
    fun b01() { loadClass("a.b.B01").getMethod("b01") }
    fun b02() { findClass("a.b.B02").getMethod("b02") }
    fun b03() { super.loadClass("a.b.B03").getMethod("b03") }
    fun b04(n: String) { parent.loadClass(n).getDeclaredConstructor().newInstance() }
    fun b05(n: String) { val c = loadClass("a.b.B05"); c.getDeclaredConstructor().newInstance() }
}
abstract class Helper { abstract fun loadClass(n: String): Class<*>; abstract fun forName(n: String): Class<*>; fun c01() { loadClass("a.b.C01").getMethod("c01") }; fun c02() { forName("a.b.C02").getMethod("c02") }; fun c03() { this.loadClass("a.b.C03").getMethod("c03") } ; fun c04(h: Helper) { h.loadClass("a.b.C04").getMethod("c04") } }
