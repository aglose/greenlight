package fields

import java.lang.reflect.Method

class Foo
open class Base(n: Int)
private val topPriv = Class.forName("a.b.TopPriv")
private val topPrivFoo = Foo::class.java

class Fields {
    fun a01() { C.getMethod("a01") }
    fun a02() { Fields.C.getMethod("a02") }
    fun a03() { D.getMethod("a03") }
    fun a04() { topPriv.getMethod("a04") }
    fun a05() { topPrivFoo.getMethod("a05") }
    fun a06() { Obj.get() }
    fun a07() { E.getMethod("a07") }
    companion object {
        private val C = Class.forName("a.b.C")
        val D = Class.forName("a.b.D")
        @JvmField val E = Class.forName("a.b.E")
        private val M: Method = Class.forName("a.b.M").getDeclaredMethod("m")
        fun a08() { C.getMethod("a08") }
        fun a09() { M.invoke(null) }
    }
}
object Obj {
    private val C = Class.forName("a.b.ObjC")
    private val L by lazy { Class.forName("a.b.ObjL") }
    private var V: Class<*>? = null
    private val T: Class<out Any> = Class.forName("a.b.ObjT")
    private val G get() = Class.forName("a.b.ObjG")
    private val Tried: Class<*>? = try { Class.forName("a.b.Tried") } catch (e: Exception) { null }
    private val Caught: Method? = runCatching { Class.forName("a.b.Caught").getDeclaredMethod("caught") }.getOrNull()
    fun get() { C.getMethod("b01") }
    fun b02() { L.getMethod("b02") }
    fun b03() { V = Class.forName("a.b.B03"); V!!.getMethod("b03") }
    fun b04() { V?.getMethod("b04") }
    fun b05() { T.getMethod("b05") }
    fun b06() { G.getMethod("b06") }
    fun b07() { Tried?.getMethod("b07") }
    fun b08(): Any? { return Caught?.invoke(null) }
    init { V = Class.forName("a.b.Init") }
    init { C.getMethod("init") }
}
object OneInit { init { val m = Class.forName("a.b.OneInit").getMethod("x"); m.invoke(null) } }
class InitAndCtor(n: Int) : Base(n) { constructor() : this(1); init { Class.forName("a.b.InitAndCtor") } }
class InitPrimary(n: Int) : Base(n) { init { Class.forName("a.b.InitPrimary") } }
class InitTwo(n: Int) { init { Class.forName("a.b.InitTwo") }; init { Foo::class.java.getMethod("two") } }
class InitDefault(c: Class<*> = Foo::class.java.superclass, m: Method = Foo::class.java.getMethod("dflt")) { init { Class.forName("a.b.InitDefault") } }
interface WithComp { companion object { init { Class.forName("a.b.WithComp") } } }
class LocalCls { fun f() { class L; L::class.java.getMethod("local"); val o = object { fun q() {} }; o.javaClass.getMethod("anon"); val p = o.javaClass; p.getMethod("anon2") } }
class Outer<T> { inner class In; class St; fun f(c: Class<T>) { c.getMethod("classT") }; fun g() { In::class.java.getMethod("in"); St::class.java.getMethod("st") } }
class Bounded<T : Foo>(private val c: Class<T>) { fun f() { c.getMethod("bounded"); c.newInstance() } }
fun <T> two(c: Class<T>) where T : Runnable, T : Foo { c.getMethod("two") }
fun <T : Comparable<T>> low(c: Class<T>) { c.getMethod("low") }
fun <T : Foo> outT(c: Class<out T>) { c.getMethod("outT") }
fun <T : Foo> kc(c: kotlin.reflect.KClass<T>) { c.java.getMethod("kc"); c.java.getDeclaredConstructor().newInstance() }
fun <T : Foo> valT(c: Class<T>) { val k = c.getDeclaredConstructor(); k.newInstance() }
fun <T : Foo> viaVal(c: Class<T>) { val d = c; d.getMethod("viaVal") }
class Other { var c: Class<*>? = null }
class Dup { fun f(o: Other, c: Class<Foo>) { o.c = Class.forName("a.b.Dup"); c.getMethod("dup") } }
class Lambda { fun f(c: Class<*>) { val g = { k: Class<Foo> -> k.getMethod("lam") }; run { val c = Foo::class.java; c.getMethod("shadow") } } }
class Arr { fun f(a: Array<Class<Foo>>) { a[0].getMethod("arr"); for (k in a) k.getMethod("loop"); a.forEach { it.getMethod("each") } } }
class Later { fun f() { var c: Class<*> = Foo::class.java; c = c.superclass; c.getMethod("later") } }
class Casts { fun f(o: Any?) { (o as? Class<Foo>)?.getMethod("casts"); val c = o as Class<Foo>; c.getMethod("casts2") } }
