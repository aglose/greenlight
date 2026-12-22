package edge

import androidx.annotation.keep.*
import java.lang.reflect.*
import lib2.*
import lib2.A as AA

class Foo { companion object { const val A = "a.b.FooA" } }
interface I
fun <T> a01(c: Class<out T>) { val m = c.getMethod("a01") }
fun <T> a02(c: Class<out T>) { c.getMethod("a02") }
fun <T : Any> a03(n: String) { val c = Class.forName(n) as Class<T> }
fun <T> a04(n: String) { val c = Class.forName(n).getConstructor().newInstance() as T }
fun <T : List<*>> a05(c: Class<T>) { val m = c.getMethod("a05") }
fun <T : List<*>> a06(n: String) { val c = Class.forName(n).getConstructor().newInstance() as T }
fun <T : java.lang.Runnable> a07(n: String) { val c = Class.forName(n).getConstructor().newInstance() as T }
fun <T : java.lang.Runnable> a08(c: Class<T>) { val m = c.getMethod("a08") }
fun <T : java.lang.Runnable> a09(c: Class<out T>) { val m = c.getMethod("a09") }
@UsesReflectionToConstruct(classConstant = I::class) fun <T : I> a10(n: String) { val c = Class.forName(n).getConstructor().newInstance() as T }
@UsesReflectionToConstruct fun <T : I> a11(n: String) { val c = Class.forName(n).getConstructor().newInstance() as T }
fun b01() { Class.forName(A) }
fun b02() { Class.forName(B) }
fun b03() { Class.forName(C) }
fun b04() { Class.forName(D) }
fun b05() { Class.forName(E) }
fun b06() { Class.forName(G) }
fun b07() { Class.forName(AA) }
fun b08() { Class.forName(Foo.A) }
fun b09() { Class.forName("$A.X") }
fun b10() { Class.forName(lib2.A) }
fun b11() { Class.forName(X) }
const val X = lib2.A + "X"
fun c01() { Class.forName("a.b.C01", false, null).getMethod("c01") }
fun c02(l: dalvik.system.DexClassLoader) { l.loadClass("a.b.C02").getMethod("c02") }
fun c03(l: MyLoader) { l.loadClass("a.b.C03").getMethod("c03") }
fun c04() { Reflect.forName("a.b.C04"); Reflect.getMethod("x") }
fun c05() { Reflect.forName("a.b.C05").getMethod("c05") }
fun c06() { Class.forName("a.b.C06"); Reflect.getMethod("x") }
fun c07() { Class.forName("a.b.C07"); Reflect.newInstance() }
fun c08() { Class.forName("a.b.C08"); Reflect.methods }
fun c09() { val r = Class<Foo>::getMethod }
fun c10() { Foo::class.java.getMethod("a.b") }
fun c11() { Foo::class.java.getMethod("") }
fun c12() { Foo::class.java.getMethod("x`y") }
fun c13() { Class.forName("a.b.C13")!!.getMethod("c13") }
fun c14() { Class.forName("a.b.C14").superclass!!.getMethod("c14") }
fun c15() { Class.forName("a.b.C15").kotlin.java.getMethod("c15") }
fun c16() { Class.forName("a.b.C16").classLoader!!.loadClass("a.b.C16b").getMethod("c16") }
fun c17() { val c = Class.forName("a.b.C17"); val d = c.superclass; d.getMethod("c17") }
fun c18() { val c = Class.forName("a.b.C18\$Inner"); c.getMethod("c18"); val e = Class.forName("a.b.C18.Inner"); e.getMethod("c18") }
val d01 = Foo::class.java
val d02: Class<*> get() = Foo::class.java
val d03: Class<*> = Foo::class.java
private val d04: Class<*> = Foo::class.java
fun d05() { d01.getMethod("d1"); d02.getMethod("d2"); d03.getMethod("d3"); d04.getMethod("d4") }
fun d06() = d04.getDeclaredField("d06").get(null) as Int
fun d07() = d04.getDeclaredField("d07").getInt(null)
class M<T : I>(private val k: Class<T>, val o: M<*>?) {
    fun e01() { listOf(1).forEach { k.getMethod("e01") } }
    fun e02() { with("x") { k.getMethod("e02") } }
    fun e03() { o?.k?.getMethod("e03") }
    fun e04() { this.k.getMethod("e04") }
    fun e05() { val s = k; s.getMethod("e05") }
    fun <T : java.lang.Runnable> e06() { k.getMethod("e06") }
    fun e07(): T { val ctor = k.getDeclaredConstructor(); ctor.isAccessible = true; return ctor.newInstance() }
    fun e08(): T = k.newInstance()
    fun e09(): T { return try { k.getDeclaredConstructor().newInstance() } catch (e: Exception) { throw RuntimeException(e) } }
    fun e10() { with(M<I>(I::class.java, null)) { k.getMethod("e10") } }
    fun M<I>.e11() { k.getMethod("e11") }
    init { k.getMethod("e12") }
    val e13 = k.getMethod("e13")
    val e14 get() = k.getMethod("e14")
    inner class In { fun e15() { k.getMethod("e15") } }
}
class P(val c: Class<out I>, private val n: String) {
    fun f01() = c.getMethod("f01")
    fun f02() = Class.forName(n).getMethod("f02")
    fun f03() = Class.forName("a.b.$n").getMethod("f03").invoke(null)
    fun f04() = Class.forName("a.b.$n")
    fun f05() = Class.forName(this.n)
}
