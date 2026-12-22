package src

import java.lang.reflect.Method
import kotlin.reflect.KClass
open class Foo { val z = 1 }
open class Bar : Foo()
const val YES = true
class A(private val c: Class<*> = Foo::class.java, val d: Class<*> = Class.forName("a.b.D"), var e: Class<*> = Foo::class.java, private val g: Class<out Foo> = Bar::class.java, private val h: Class<Foo>? = null, k: Class<*> = Foo::class.java) {
    private val fromParam = k
    private val fromParam2 = c
    private val m0 = k.getMethod("m0")
    init { k.getMethod("i0") }
    fun a01() { c.getMethod("a01") }
    fun a02() { d.getMethod("a02") }
    fun a03() { e.getMethod("a03") }
    fun a04() { g.getMethod("a04") }
    fun a05() { h?.getMethod("a05") }
    fun a06() { this.c.getMethod("a06") }
    fun a07(o: A) { o.c.getMethod("a07") }
    fun a08() { fromParam.getMethod("a08") }
    fun a09() { fromParam2.getMethod("a09") }
    fun a10() { if (c != String::class.java) c.getMethod("a10") }
    fun a11() { val x = c; x.getMethod("a11") }
    fun a12() { c.newInstance() }
    fun a13() { c.getDeclaredConstructor().newInstance() }
    fun a14() { c.getDeclaredConstructor().newInstance() as Foo }
    fun a15() { e = Bar::class.java; e.getMethod("a15") }
    fun a16() { run { c.getMethod("a16") } }
}
class B {
    fun b01(p: Class<*> = Foo::class.java) { p.getMethod("b01") }
    fun b02(p: Class<out Foo> = Bar::class.java) { p.getMethod("b02") }
    fun b03(p: Class<out Foo> = Bar::class.java) { p.getDeclaredConstructor().newInstance() }
    fun b04() { val c: Class<out Foo> = Bar::class.java; c.getMethod("b04") }
    fun b05() { val c: Class<out Any> = Bar::class.java; c.getMethod("b05") }
    fun b06() { val c: Class<*> = if (YES) Foo::class.java else Bar::class.java; c.getMethod("b06") }
    fun b07() { val c = if (YES) Foo::class.java else Bar::class.java; c.getMethod("b07") }
    fun b08(b: Boolean) { val c = if (b) Foo::class.java else Foo::class.java; c.getMethod("b08") }
    fun b09(b: Boolean) { val c: Class<out Foo> = if (b) Bar::class.java else Foo::class.java; c.getMethod("b09") }
    fun b10(b: Int) { val c = when (b) { 1 -> Foo::class.java; else -> Bar::class.java }; c.getMethod("b10") }
    fun b11() { val cs = listOf(Foo::class.java, Bar::class.java); cs.forEach { it.getMethod("b11") } }
    fun b12() { for (c in listOf(Foo::class.java, Bar::class.java)) c.getMethod("b12") }
    fun b13() { val c = Foo().javaClass; c.getMethod("b13") }
    fun b14() { Foo().javaClass.getMethod("b14") }
    fun b15(f: Foo?) { f?.let { it.javaClass.getMethod("b15") } }
    fun b16(f: Any) { if (f is Foo) f.javaClass.getMethod("b16") }
    fun b17(f: Any) { (f as Foo).javaClass.getMethod("b17") }
    fun b18(f: Any) { f as Foo; f.javaClass.getMethod("b18") }
    fun b19(f: Any) { val g = f as? Foo ?: return; g.javaClass.getMethod("b19") }
    fun b20(m: Map<String, Any>) { m["x"]!!.javaClass.getMethod("b20") }
    fun b21(l: List<Foo>) { l.first().javaClass.getMethod("b21") }
    fun b22(l: List<Foo>) { l.map { it.javaClass }.first().getMethod("b22") }
    fun b23(l: List<Foo>) { l.map { it.javaClass.getMethod("b23") } }
    fun b24(k: KClass<Foo>) { val c = k.java; c.getMethod("b24") }
    fun b25(k: KClass<out Foo>) { val c = k.java; c.getMethod("b25") }
    fun b26(k: KClass<*>) { val c = k.java; c.getMethod("b26") }
    fun b27(k: KClass<*>) { val c = k.java as Class<Foo>; c.getMethod("b27") }
    fun b28(k: KClass<*>) { k.java.name; k.javaObjectType.getMethod("b28") }
    fun b29(s: String) { s.javaClass.getMethod("b29") }
    fun b30(i: Int) { i.javaClass.getMethod("b30") }
    fun b31(i: List<String>) { i.javaClass.getMethod("b31") }
    fun b32(i: Array<Foo>) { i.javaClass.getMethod("b32") }
    fun b33(i: () -> Unit) { i.javaClass.getMethod("b33") }
    fun b34(i: Runnable) { i.javaClass.getMethod("b34") }
    fun b35(i: Enum<*>) { i.javaClass.getMethod("b35") }
    fun b36(i: Throwable) { i.javaClass.getMethod("b36") }
    fun b37(i: Pair<Foo, Foo>) { i.javaClass.getMethod("b37") }
    fun b38(i: kotlin.text.Regex) { i.javaClass.getMethod("b38") }
    fun b39() { Foo::class.java.classLoader!!.loadClass("a.b.B39").getMethod("b39") }
    fun b40() { Foo::class.java.superclass.getMethod("b40") }
    fun b41() { Foo::class.java.interfaces[0].getMethod("b41") }
    fun b42() { Foo::class.java.declaredClasses.first().getMethod("b42") }
    fun b43() { Foo::class.java.enclosingClass?.getMethod("b43") }
    fun b44() { Class.forName("a.b.B44").componentType.getMethod("b44") }
    fun b45() { Foo::class.java.getDeclaredField("z").type.getMethod("b45") }
    fun b46() { val c = Class.forName("a.b.B46", false, javaClass.classLoader); c.getMethod("b46") }
    fun b47() { val c: Class<*>? = runCatching { Class.forName("a.b.B47") }.getOrNull(); c?.getMethod("b47") }
    fun b48() { val c: Class<*>? = null; c?.getMethod("b48") }
    fun b49() { var c: Class<*>? = null; c?.getMethod("b49") }
    fun b50() { val c = Foo::class; c.java.getMethod("b50") }
    fun b51() { val c = Class.forName("a.b.B51").kotlin; c.java.getMethod("b51") }
    fun b52() { val c = Class.forName("a.b.B52"); if (c != null) c.getMethod("b52") }
    fun b53() { val c = Class.forName("a.b.B53"); if (Foo::class.java.isAssignableFrom(c)) c.getMethod("b53") }
    fun b54() { val c: Class<*>; if (YES) { c = Class.forName("a.b.B54") } else { c = Class.forName("a.b.B54b") }; c.getMethod("b54") }
    fun b55() { val c: Class<*>; try { c = Class.forName("a.b.B55") } catch (e: Exception) { return }; c.getMethod("b55") }
    fun b56() { val c = arrayOf<Class<*>>(Foo::class.java)[0]; c.getMethod("b56") }
    fun b57() { val (c) = listOf(Foo::class.java); c.getMethod("b57") }
    fun b58(m: Method) { val c = m.declaringClass; c.getMethod("b58") }
    fun b59(m: Method) { val c = m.parameterTypes[0]; c.getMethod("b59") }
    fun b60() { val c = Foo::class.java as Class<*>; c.getMethod("b60") }
    fun b61() { val c = Foo::class.java as Class<out Any>; c.getMethod("b61") }
    fun b62() { val c = Foo::class.java as Class<Bar>; c.getMethod("b62") }
    fun b63() { (Foo::class.java as Class<Bar>).getMethod("b63") }
    fun b64() { Foo::class.java.asSubclass(Bar::class.java).getMethod("b64") }
    fun b65(c: Class<*>) { c.asSubclass(Bar::class.java).getMethod("b65") }
    fun b66(c: Class<*>, d: Class<Bar>) { c.asSubclass(d).getMethod("b66") }
}
