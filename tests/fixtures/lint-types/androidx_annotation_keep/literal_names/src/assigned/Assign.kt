package assigned

import java.lang.reflect.Method

open class Foo { fun x() {} }
class Bar : Foo()
class Baz : Foo()

class J1 { private val c: Class<out Foo>; init { c = Bar::class.java }; constructor() { c.getMethod("j1") } }
class J2 { private val c: Class<out Foo>; init { c.getMethod("j2") }; constructor() { c = Bar::class.java } }
class J3 { private var c: Class<out Foo>; init { c = Bar::class.java }; constructor() { c.getMethod("j3"); c = Baz::class.java } }
class J4(p: Int) { private var c: Class<out Foo>; init { c = Bar::class.java }; init { c.getMethod("j4"); c = Baz::class.java } }
class J5(p: Int) { private var c: Class<out Foo> = Foo::class.java; init { c = Bar::class.java }; constructor() : this(1) { c.getMethod("j5") } }
class J6 { var c: Class<out Foo> = Bar::class.java; fun f() { c.getMethod("j6"); this.c.getMethod("j6b") }; fun g(o: J6) { o.c.getMethod("j6c") } }
class J7 { var c: Class<out Foo> = Bar::class.java; fun f() { val r = Runnable { c = Baz::class.java }; c.getMethod("j7") } }
class J8 { fun f(c: Class<out Foo>) { val r = object : Runnable { override fun run() { val c = Baz::class.java; c.getMethod("j8a") } }; c.getMethod("j8") } }
class J9 { fun f(c: Class<out Foo>) { object { var c: Class<out Foo>? = null; fun g() { c = Bar::class.java } }; c.getMethod("j9") } }
class K1 { lateinit var c: Class<out Foo>; fun f(o: K1) { o.c = Bar::class.java; c.getMethod("k1") } }
class K2(val c: Class<out Foo>) { fun f() { c.getMethod("k2") }; constructor() : this(Bar::class.java) }
class K3(val c: Class<out Foo> = Bar::class.java) { fun f() { c.getMethod("k3") }; fun g(o: K3) { o.c.getMethod("k3b") }; val m = c.getMethod("k3c"); init { c.getMethod("k3d") } }
open class K4 { protected val c: Class<out Foo> = Bar::class.java; @JvmField val d: Class<out Foo> = Bar::class.java; open val e: Class<out Foo> get() = Bar::class.java }
class K5 : K4() { fun f() { c.getMethod("k5"); d.getMethod("k5b"); e.getMethod("k5c") } }
class K6 { fun f(b: Boolean) { val c = if (b) Bar::class.java else Baz::class.java; c.getMethod("k6") } }
class K7 { fun f(b: Boolean) { val c: Class<out Foo> = if (b) Bar::class.java else Baz::class.java; c.getMethod("k7") } }
class K8 { fun f(b: Boolean) { val c: Class<out Foo> = Bar::class.java; c.getMethod("k8"); val d: Class<*> = Bar::class.java; d.getMethod("k8b") } }
class K9 { fun f(b: Boolean) { val c = Bar::class.java as Class<out Foo>; c.getMethod("k9"); (Bar::class.java as Class<*>).getMethod("k9b") } }
class L1 { fun f(cs: List<Class<out Foo>>) { for (c in cs) c.getMethod("l1"); cs.forEach { c -> c.getMethod("l1b") }; cs[0].getMethod("l1c") } }
class L2 { companion object { private val C: Class<out Foo> = Bar::class.java; val D: Class<out Foo> = Bar::class.java; const val N = "l2" }; fun f() { C.getMethod(N); D.getMethod(N) } }
class L3 { private val m: Method; init { m = Foo::class.java.getMethod("l3") }; constructor() { m.invoke(null) } }
class L4 { private val m: Method; init { m.invoke(null) }; constructor() { m = Foo::class.java.getMethod("l4") } }
class L5(a: Int) { private val m: Method; init { m = Foo::class.java.getMethod("l5") }; init { m.invoke(null) } }
class L6 { fun f(o: Any) { val c = o.javaClass; var k: Class<*>? = c; while (k != null) { k.declaredFields.forEach { it.get(o) }; k = k.superclass } } }
class L7 { fun f(o: Foo) { var k: Class<*> = o.javaClass; k.getMethod("l7"); k = k.superclass; k.getMethod("l7b") } }
class L8 { fun f(o: Foo) { var k: Class<in Foo>? = o.javaClass; k = k?.superclass; k!!.getMethod("l8b") } }
class L9 { val c get() = Bar::class.java; fun f() { c.getMethod("l9") }; val d by lazy { Bar::class.java }; fun g() { d.getMethod("l9b") }; val e: Class<*> = Bar::class.java; fun h() { e.getMethod("l9c") }; private val i: Class<*> = Bar::class.java; fun j() { i.getMethod("l9d") } }
class M1<T : Foo>(val c: Class<T>) { fun f() { c.getMethod("m1") }; fun g(o: M1<Bar>) { o.c.getMethod("m1b") } }
class M2<T>(private val c: Class<T>) { fun f() { c.getMethod("m2") }; fun <R : Foo> g(d: Class<R>) { d.getMethod("m2b") } }
inline fun <reified T : Foo> m3() { val c = T::class.java; c.getMethod("m3"); T::class.java.getMethod("m3b") }
fun <T : Foo> m4(c: Class<T>) { val d: Class<T> = c; d.getMethod("m4"); val e = c; e.getMethod("m4b") }
