package own

import java.lang.reflect.*

open class Foo { val f = 1; open fun q() { javaClass.getMethod("q0"); this.javaClass.getDeclaredField("q1"); javaClass.simpleName; javaClass.superclass.getDeclaredMethod("q2") } }
class Bar : Foo() { override fun q() { javaClass.getMethod("q3"); super.javaClass.getMethod("q4") } }
class G<T : Foo>(val t: T, private val k: Class<T>, val ks: List<Class<out T>>) {
    fun a01() { t.javaClass.getMethod("a01").invoke(t) }
    fun a02() { k.getMethod("a02").invoke(t) }
    fun a03() { k.newInstance() }
    fun a04() { ks[0].getMethod("a04") }
    fun a05() { ks.first().getDeclaredConstructor().newInstance() }
    fun a06() { for (k in ks) k.newInstance() }
    fun a07() { ks.forEach { it.newInstance() } }
    fun a08() { ks.map { it.getMethod("a08") } }
    fun a09(m: Map<String, Class<out Foo>>) { m["x"]!!.newInstance() }
    fun a10(m: Map<String, Class<out Foo>>) { m.getValue("x").getMethod("a10") }
    fun a11(m: Map<String, Class<out Foo>>) { m["x"]?.getMethod("a11") }
    fun a12(m: Pair<Class<Foo>, Int>) { m.first.getMethod("a12") }
    fun a13(m: Pair<Class<Foo>, Int>) { val (c, i) = m; c.getMethod("a13") }
    fun a14(vararg c: Class<Foo>) { c[0].getMethod("a14") }
    fun a15(vararg c: Class<Foo>) { for (x in c) x.getMethod("a15") }
    fun a16(c: () -> Class<Foo>) { c().getMethod("a16") }
    fun a17(c: Class<Foo>.() -> Unit) { Foo::class.java.c() }
    fun a18(c: Any) { (c as Class<Foo>).getMethod("a18") }
    fun a19(c: Any) { if (c is Class<*>) c.getMethod("a19") }
    fun a20(c: Any?) { c?.javaClass?.getMethod("a20") }
    fun a21(c: Any?) { c!!.javaClass.getMethod("a21") }
    fun a22(c: CharSequence) { c.javaClass.getMethod("a22") }
    fun a23(c: String) { c.javaClass.getMethod("a23") }
    fun a24(c: Int) { c.javaClass.getMethod("a24") }
    fun a25(c: List<Foo>) { c.javaClass.getMethod("a25") }
    fun a26(c: Array<Foo>) { c.javaClass.getMethod("a26") }
    fun a27(c: () -> Unit) { c.javaClass.getMethod("a27") }
    fun a28(c: Foo?) { (c ?: return).javaClass.getMethod("a28") }
    fun a29(c: Foo) { with(c) { javaClass.getMethod("a29") } }
    fun a30(c: Foo) { c.apply { javaClass.getMethod("a30") } }
    fun a31(c: Foo) { c.run { this.javaClass.getMethod("a31") } }
    fun a32(c: Foo) { c.let { it.javaClass.getMethod("a32") } }
    fun a33() { object : Foo() {}.javaClass.getMethod("a33") }
    fun a34() { val o = object : Foo() {}; o.javaClass.getMethod("a34") }
    fun a35() { class L; L().javaClass.getMethod("a35"); L::class.java.getMethod("a35b") }
    fun a36() { Foo().javaClass.getMethod("a36") }
    fun a37(c: Class<Foo>?) { val d = c ?: Foo::class.java; d.getMethod("a37") }
    fun a38(c: Class<Foo>, b: Boolean) { val d = if (b) c else Bar::class.java; d.getMethod("a38") }
    fun a39() { val d: Class<*> = Foo::class.java; d.getMethod("a39") }
    fun a40() { var d: Class<*> = Foo::class.java; d = d.superclass; d.getMethod("a40") }
    fun a41() { var d: Class<*>? = Foo::class.java; while (d != null) { d.getDeclaredMethod("a41"); d = d.superclass } }
    fun a42() { val x = Foo::class.java; val y = x; val z = y; z.getMethod("a42") }
    fun a43() { val c = Foo::class; c.java.getMethod("a43"); c.javaObjectType.getMethod("a43b") }
    fun a44() { Foo::class.javaObjectType.getMethod("a44"); Int::class.javaObjectType.getMethod("a44b"); Int::class.java.getMethod("a44c") }
    fun a45() { java.lang.String::class.java.getMethod("a45"); String::class.java.getMethod("a45b"); List::class.java.getMethod("a45c"); MutableList::class.java.getMethod("a45d"); Map.Entry::class.java.getMethod("a45e") }
    fun a46() { Array<Foo>::class.java.getMethod("a46"); IntArray::class.java.getMethod("a46b"); Any::class.java.getMethod("a46c"); Unit::class.java.getMethod("a46d"); Nothing::class.java.getMethod("a46e") }
    fun a47() { Thread::class.java.getDeclaredField("a47"); android.view.View::class.java.getDeclaredMethod("a47b"); android.app.Activity::class.java.getMethod("a47c") }
    fun a48(e: Enum<*>) { e.javaClass.getField("a48"); e.declaringJavaClass.getField("a48b") }
    fun a49(c: Class<Foo>) { c.superclass.getMethod("a49"); c.enclosingClass.getMethod("a49b"); c.componentType.getMethod("a49c"); c.declaredClasses.first().getMethod("a49d") }
    fun a50(f: Field) { f.type.getMethod("a50"); f.declaringClass.getMethod("a50b"); f.get(null).javaClass.getMethod("a50c") }
    fun a51(m: Method) { m.returnType.getMethod("a51"); m.parameterTypes[0].getMethod("a51b"); m.invoke(null)::class.java.getMethod("a51c") }
    companion object { inline fun <reified T : Foo> b01() = T::class.java.newInstance(); inline fun <reified T> b02() = T::class.java.getDeclaredField("b02"); fun <T> b03(c: Class<T>) = c.newInstance(); fun <T> b04(c: Class<T>): T where T : Foo, T : Runnable = c.newInstance(); fun <A, B : A> b05(c: Class<B>) = c.getMethod("b05"); fun <T : Comparable<T>> b06(c: Class<T>) = c.getMethod("b06"); fun <T : Any?> b07(c: Class<T>) = c.getMethod("b07"); fun <T : List<Foo>> b08(c: Class<T>) = c.getMethod("b08") }
}
