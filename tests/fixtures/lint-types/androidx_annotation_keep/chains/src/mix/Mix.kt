package mix

import androidx.annotation.keep.*
import java.lang.reflect.*

interface I { fun go() }
class Foo { class Nest; inner class Inn }
class Gen<T>
typealias FooAlias = Foo

@UsesReflectionToConstruct(classConstant = I::class) fun <T : I> a01(c: Class<T>): T = c.getDeclaredConstructor().newInstance()
@UsesReflectionToConstruct(classConstant = Foo::class) fun <T : I> a02(c: Class<T>): T = c.getDeclaredConstructor().newInstance()
@UsesReflectionToConstruct(className = "T") fun <T : I> a03(c: Class<T>): T = c.getDeclaredConstructor().newInstance()
@UsesReflectionToConstruct(className = "mix.I") fun <T : I> a04(c: Class<T>): T { val k = c.getDeclaredConstructor(); return k.newInstance() }
fun b01(c: Class<Gen<*>>) { val k = c.getDeclaredConstructor(); k.newInstance() }
fun b02(c: Class<Gen<*>>) { val k = c.getMethod("b02"); k.invoke(null) }
fun b03(c: Class<Gen<String>>) { val k = c.getMethod("b03"); k.invoke(null) }
fun b04(c: Class<out Gen<*>>) { val k = c.getMethod("b04"); k.invoke(null) }
fun b05(c: Class<out Foo>) { val k = c.getDeclaredConstructor(); k.newInstance() }
fun b06(c: Class<in Foo>) { val k = c.getDeclaredConstructor(); k.newInstance() }
fun b07(c: Class<Foo.Nest>) { val k = c.getDeclaredConstructor(); k.newInstance() }
fun b08(c: Class<Foo.Inn>) { val k = c.getDeclaredConstructor(); k.newInstance() }
fun b09(c: Class<FooAlias>) { val k = c.getDeclaredConstructor(); k.newInstance() }
fun <T : I> b10(c: Class<T>) { val k = c.getMethod("b10"); k.invoke(null) }
fun <T : I> b11(c: Class<out T>) { val k = c.getMethod("b11"); k.invoke(null) }
fun <T : I> b12(c: Class<T>) { c.getDeclaredConstructor().apply { isAccessible = true }.newInstance() }
fun <T : I> b13(c: Class<T>) { c.getMethod("b13").invoke(null) }
fun <T : I> b14(c: Class<T>) { val k = c.getDeclaredField("b14"); k.get(null) }
fun <T : I> b15(c: Class<T>) { val k = c.methods.first { it.name == "b15" }; k.invoke(null) }
fun <T> b16(c: Class<T>) { val k = c.getDeclaredConstructor(); k.newInstance() }
fun <T : I> b17(c: Class<T>) { (c.getDeclaredConstructor()).newInstance() }
fun <T : I> b18(c: Class<T>) { c.getDeclaredConstructor()!!.newInstance() }
fun <T : I> b19(c: Class<T>?) { c?.getDeclaredConstructor()?.newInstance() }
class K<T : I>(val c: Class<T>) {
    fun d01(c: Class<T>) { c.getDeclaredConstructor().newInstance() }
    fun d02(c: Class<T>) { (c.getDeclaredConstructor()).newInstance() }
    fun d03(c: Class<T>?) { c?.getDeclaredConstructor()?.newInstance() }
    fun d04(c: Class<T>) { c.getMethod("d04").invoke(null) }
    fun d05(c: Class<T>) { val m = c.getMethod("d05"); m.invoke(null) }
    fun d06(c: Class<out T>) { c.getMethod("d06").invoke(null) }
    fun d07(c: Class<out T>) { c.getConstructor(Int::class.java).newInstance(1) }
    fun d08(c: Class<T>) { val m = c.getMethod("d08") }
    fun d09(c: Class<T>) { val m = c.constructors }
    fun d10(n: String) { val c = Class.forName(n) as Class<out T>; c.getMethod("d10") }
    fun d11(n: String) { val c = Class.forName(n) as Class<out T>; c.getDeclaredConstructor().newInstance() }
    fun d12(n: String) = Class.forName(n) as Class<out T>
    @UsesReflectionToConstruct(classConstant = I::class) fun d13(c: Class<T>) { c.getDeclaredConstructor().newInstance() }
    val d14: (Class<T>) -> Any = { it.getMethod("d14") }
    init { val z = c; z.getMethod("d15") }
}
object Reg {
    private val ctor: Constructor<*>? = try { Class.forName("a.b.R1").getDeclaredConstructor(Int::class.javaPrimitiveType).also { it.isAccessible = true } } catch (_: Throwable) { null }
    private val clazz by lazy { Class.forName("a.b.R2") }
    private val m = clazz.getMethod("r2")
    val f: Field by lazy(LazyThreadSafetyMode.NONE) { Foo::class.java.getDeclaredField("r3") }
    fun e01() { m.invoke(null); ctor?.newInstance(1) }
    fun e02() { clazz.getMethod("e02").invoke(null) }
    fun e03(vararg n: String) { Class.forName(n[0]).getMethod("e03").invoke(null, *n) }
    fun e04() = buildString { append(Class.forName("a.b.E04").getMethod("e04").invoke(null)) }
    fun e05(b: Boolean) { val m = if (b) Foo::class.java.getMethod("e05") else null; m?.invoke(null) }
    fun e06(b: Boolean) { val c = Foo::class.java; val m = when { b -> c.getMethod("e06") else -> c.getMethod("e06b") }; m(null) }
    fun e07(l: List<Method>) { l.forEach { it.invoke(null) }; val m = Foo::class.java.getMethod("e07"); l.first().invoke(null) }
    fun e08() { val m = Foo::class.java.getMethod("e08"); m.let { x -> x.invoke(null) } }
    fun e09() { val m = Foo::class.java.getMethod("e09"); m.let(::println); m.also(Method::isAccessible); m.apply { invoke(null) } }
    fun e10() { val m = Foo::class.java.getMethod("e10"); val h = m::invoke; h(null, arrayOf()) }
    fun e11() { val ms = arrayOf(Foo::class.java.getMethod("e11")); ms[0].invoke(null) }
    fun e12(cb: (Method) -> Unit) { cb(Foo::class.java.getMethod("e12")) }
    fun e13(m: MutableMap<String, Method>) { m["x"] = Foo::class.java.getMethod("e13"); m["x"]?.invoke(null) }
    fun e14(m: MutableMap<String, Method>) { val g = m.getOrPut("x") { Foo::class.java.getMethod("e14") }; g.invoke(null) }
    fun e15() { val (a, b) = Foo::class.java.getMethod("e15") to Foo::class.java.getMethod("e15b"); a.invoke(null); b.invoke(null) }
    fun e16() { val m = Foo::class.java.getMethod("e16"); try { m.invoke(null) } catch (e: InvocationTargetException) { throw e.targetException } }
    fun e17() { var i = 0; while (i < 3) { val m = Foo::class.java.getMethod("e17"); if (m.invoke(null) == null) break; i++ } }
    fun e18(o: Any) { val m = o.javaClass.getMethod("e18"); m.invoke(o) }
    fun e19(o: Any) { val m = o.javaClass.getDeclaredField("e19"); m.isAccessible = true; val v = m.get(o) as? Foo }
    fun e20(o: Any?) { o?.javaClass?.getMethod("e20")?.invoke(o) }
    fun e21(o: Any?) { o?.let { it.javaClass.getMethod("e21").invoke(it) } }
    fun e22(o: Any) { o.javaClass.let { c -> c.getMethod("e22").invoke(o) } }
    fun e23(o: Any) { o.javaClass.run { getMethod("e23").invoke(o) } }
    fun e24() { Foo::class.java.run { getMethod("e24").invoke(null) } }
    fun e25() { with(Foo::class.java) { getDeclaredField("e25").get(null) } }
    fun e26() { Class.forName("a.b.E26").apply { getMethod("e26").invoke(null) } }
    fun e27() { Class.forName("a.b.E27").let { it.getMethod("e27").invoke(null) } }
    fun e28() { Class.forName("a.b.E28").let { Log(it) } }
    fun Log(a: Any) {}
}
