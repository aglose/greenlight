package tv

import java.lang.reflect.*

interface I { fun go() }
fun <T : I> a01(n: String) { val c = Class.forName(n) as Class<T> }
fun <T : I> a02(n: String) { val c = Class.forName(n) as Class<out T> }
fun <T : I> a03(n: String) { val c = Class.forName(n).getConstructor().newInstance() as T }
fun <T : I> a04(n: String) { val c = Class.forName(n).getConstructor().newInstance() as? T }
fun <T : I> a05(n: String) { val o = Class.forName(n).getConstructor().newInstance(); val p = o as T }
fun <T : I> a06(c: Class<T>) { val x = run { c.getMethod("a06") } }
fun <T : I> a07(c: Class<T>) { val x by lazy { c.getMethod("a07") } }
fun <T : I> a08(c: Class<T>) { val x = object : Runnable { override fun run() { c.getMethod("a08") } } }
fun <T : I> a09(c: Class<out T>) { val x = { c.getMethod("a09") } }
fun <T : I> a10(c: Class<out T>) { val x = object : Runnable { override fun run() { c.getMethod("a10") } } }
fun <T : I> a11(c: Class<out T>) { var y: Method? = null; y = c.getMethod("a11"); y.invoke(null) }
fun <T : I> a12(c: Class<out T>) { for (m in c.declaredMethods) { m.name } }
fun <T : I> a13(c: Class<out T>) { if (c.getMethod("a13") != null) { println(c.getMethod("a13b")) } }
fun <T : I> a14(c: Class<out T>) { val (x, y) = c.getMethod("a14") to 1 }
fun <T : I> a15(c: Class<out T>) { when (val x = c.getMethod("a15")) { null -> {} else -> x.invoke(null) } }
fun <T : I> a16(c: Class<out T>) = try { val x = 1; c.getMethod("a16") } catch (e: Exception) { null }
fun <T : I> a17(c: Class<out T>) { fun g() { c.getMethod("a17") } }
fun <T : I> a18(c: Class<T>) { fun g() { c.getMethod("a18"); val z = c.getMethod("a18b") } }
fun <T : I> a19(c: Class<out T>) { val d = c; d.getMethod("a19") }
fun <T : I> a20(c: Class<out T>) { var d: Class<out T>? = null; d = c; d.getMethod("a20") }
class K<T : I>(private val cc: Class<T>, private val oc: Class<out T>) {
    fun b01(n: String) { val c = Class.forName(n) as Class<T> }
    fun b02(n: String) { val c = Class.forName(n) as Class<out T> }
    fun b03(n: String) { val c = Class.forName(n).getConstructor().newInstance() as T }
    fun b04(n: String) { val o = Class.forName(n).getConstructor().newInstance(); val p = o as T }
    fun b05(n: String) { val o = Class.forName(n).getConstructor().newInstance(); (o as T).go() }
    fun b06(c: Class<T>) { val x = run { c.getMethod("b06") } }
    fun b07(c: Class<T>) { val x = object : Runnable { override fun run() { c.getMethod("b07") } } }
    fun b08(c: Class<T>) { for (m in c.declaredMethods) { m.name } }
    fun b09(c: Class<T>) { val d = c; d.getMethod("b09") }
    fun b10(c: Class<T>) { var y: Method? = null; y = c.getMethod("b10"); y.invoke(null) }
    fun b11(c: Class<T>) { return Unit.also { c.getMethod("b11") } }
    fun b12(n: String) { val c = Class.forName(n) as Class<T>; c.getMethod("b12") }
    fun b13(n: String) { val c: Class<T> = Class.forName(n) as Class<T>; c.newInstance() }
    fun b14(n: String): T { val c = Class.forName(n) as Class<T>; return c.newInstance() }
    val b15 = cc.getMethod("b15")
    val b16 = Class.forName("a.b.C") as Class<T>
    val b17: T = Class.forName(System.getProperty("x")!!).getConstructor().newInstance() as T
    fun b18() { cc.getMethod("b18"); oc.getMethod("b18b"); val x = cc.getMethod("b18c") }
    fun b19() = cc.getDeclaredConstructor().newInstance()
    private val m by lazy { cc.getMethod("b20") }
}
