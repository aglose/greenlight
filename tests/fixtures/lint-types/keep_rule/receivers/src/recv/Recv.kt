package recv

import java.lang.reflect.Method

interface Bar { fun m() }
interface Gen<T>
interface Two<A, B>
open class Foo { class Nested; companion object }
object Single
enum class En { A }
typealias Alias = Foo

val topClass = Foo::class.java
val topFor = Class.forName("a.b.TopFor")
var topVar = Class.forName("a.b.TopVar")
val topTyped: Class<*> = Class.forName("a.b.TopTyped")

class Recv(private val ctor: Class<*>, val ctorFoo: Class<Foo>) {
    private val memberClass = Foo::class.java
    private val memberFor = Class.forName("a.b.MemberFor")
    private var memberVar = Class.forName("a.b.MemberVar")
    private val memberTyped: Class<*> = Class.forName("a.b.MemberTyped")
    private var memberNull: Class<*>? = null
    private lateinit var memberLate: Class<*>
    val memberGetter get() = Class.forName("a.b.MemberGetter")
    private val memberLazy by lazy { Class.forName("a.b.MemberLazy") }

    fun a01() { Foo::class.java.getDeclaredMethod("a01") }
    fun a02() { Bar::class.java.getMethod("a02") }
    fun a03() { Gen::class.java.getMethod("a03") }
    fun a04() { Two::class.java.getMethod("a04") }
    fun a05() { Foo.Nested::class.java.getMethod("a05") }
    fun a06() { Single::class.java.getMethod("a06") }
    fun a07() { En::class.java.getMethod("a07") }
    fun a08() { String::class.java.getMethod("a08") }
    fun a09() { List::class.java.getMethod("a09") }
    fun a10() { Int::class.java.getMethod("a10") }
    fun a11() { Int::class.javaPrimitiveType!!.getMethod("a11") }
    fun a12() { Int::class.javaObjectType.getMethod("a12") }
    fun a13() { Array<Foo>::class.java.getMethod("a13") }
    fun a14() { Foo::class.javaObjectType.getMethod("a14") }
    fun a15() { Alias::class.java.getMethod("a15") }
    fun a16() { android.view.View::class.java.getMethod("a16") }
    fun a17() { Any::class.java.getMethod("a17") }
    fun a18() { Unit::class.java.getMethod("a18") }
    fun a19() { Foo.Companion::class.java.getMethod("a19") }
    fun a20() { IntArray::class.java.getMethod("a20") }

    fun b01(f: Foo) { f.javaClass.getMethod("b01") }
    fun b02() { javaClass.getMethod("b02") }
    fun b03() { this.javaClass.getMethod("b03") }
    fun b04(f: Foo) { f::class.java.getMethod("b04") }
    fun b05() { this::class.java.getMethod("b05") }
    fun b06(f: Foo) { (f as Object).getClass().getMethod("b06") }
    fun b07(f: Foo) { f.javaClass.superclass.getMethod("b07") }
    fun b08(f: Foo?) { f?.javaClass?.getMethod("b08") }
    fun b09(f: Foo?) { f!!.javaClass.getMethod("b09") }
    fun b10(f: android.view.View) { f.javaClass.getMethod("b10") }
    fun b11(f: Any) { f.javaClass.getMethod("b11") }
    fun b12(f: Foo) { val c = f.javaClass; c.getMethod("b12") }
    fun b13(f: Foo) { val c = f::class.java; c.getMethod("b13") }
    fun b14(f: Foo) { f::class.java.superclass!!.getMethod("b14") }
    fun b15(f: Foo) { with(f) { javaClass.getMethod("b15") } }
    fun b16(f: Gen<String>) { f.javaClass.getMethod("b16") }
    fun b17(f: Gen<String>) { val c = f.javaClass; c.getMethod("b17") }

    fun c01() { Class.forName("a.b.C01").getMethod("c01") }
    fun c02(n: String) { Class.forName(n).getMethod("c02") }
    fun c03(l: ClassLoader) { l.loadClass("a.b.C03").getMethod("c03") }
    fun c04(l: ClassLoader, n: String) { l.loadClass(n).getMethod("c04") }
    fun c05() { val c = Class.forName("a.b.C05"); c.getMethod("c05") }
    fun c06(n: String) { val c = Class.forName(n); c.getMethod("c06") }
    fun c07() { val c: Class<*> = Class.forName("a.b.C07"); c.getMethod("c07") }
    fun c08() { var c = Class.forName("a.b.C08"); c.getMethod("c08") }
    fun c09() { var c = Class.forName("a.b.C09"); c = Class.forName("a.b.C09b"); c.getMethod("c09") }
    fun c10(b: Boolean) { var c = Class.forName("a.b.C10"); if (b) { c = Class.forName("a.b.C10b") }; c.getMethod("c10") }
    fun c11() { Class.forName("a.b.C11", false, null).getMethod("c11") }
    fun c12() { Class.forName("android.view.View").getMethod("c12") }
    fun c13() { Class.forName("a.b.C13\$D").getMethod("c13") }
    fun c14() { val n = "a.b.C14"; Class.forName(n).getMethod("c14") }
    fun c15() { Class.forName("a.b.C15")!!.getMethod("c15") }
    fun c16() { (Class.forName("a.b.C16")).getMethod("c16") }
    fun c17() { Class.forName("a.b.C17")?.getMethod("c17") }
    fun c18() { val c = Class.forName("a.b.C18"); val d = c; d.getMethod("c18") }
    fun c19() { val c = try { Class.forName("a.b.C19") } catch (e: Exception) { null }; c?.getMethod("c19") }
    fun c20() { val c = try { Class.forName("a.b.C20") } catch (e: Exception) { return }; c.getMethod("c20") }
    fun c21() { Class.forName("a.b.C21").apply { getMethod("c21") } }
    fun c22() { with(Class.forName("a.b.C22")) { getMethod("c22") } }
    fun c23() { Class.forName("a.b.C23").let { it.getMethod("c23") } }
    fun c24() { Class.forName("a.b.C24").superclass.getMethod("c24") }
    fun c25() { Class.forName("a.b.C25").kotlin.java.getMethod("c25") }
    fun c26() { Class.forName("Foo").getMethod("c26") }

    fun c28() { Class.forName("int").getMethod("c28") }
    fun c29() { Class.forName("a.b").getMethod("c29") }
    fun c30() { Class.forName("org.json.JSONObject").getMethod("c30") }
    fun c31() { Class.forName("com.google.Foo").getMethod("c31") }
    fun c32() { Class.forName("recv.Foo").getMethod("c32") }
    fun c33() { Class.forName("recv.Foo\$Nested").getMethod("c33") }


    fun c36() { Class.forName("com.android.internal.X").getMethod("c36") }
    fun c37() { Class.forName("libcore.X").getMethod("c37") }
    fun c38() { val c = Class.forName("a.b.C38") ?: return; c.getMethod("c38") }

    fun d01(c: Class<*>) { c.getMethod("d01") }
    fun d02(c: Class<Foo>) { c.getMethod("d02") }
    fun d03(c: Class<out Foo>) { c.getMethod("d03") }
    fun d04(c: Class<in Foo>) { c.getMethod("d04") }
    fun <T> d05(c: Class<T>) { c.getMethod("d05") }
    fun <T : Foo> d06(c: Class<T>) { c.getMethod("d06") }
    fun d07(c: Class<Gen<String>>) { c.getMethod("d07") }
    fun d08(c: Class<out Gen<String>>) { c.getMethod("d08") }
    fun d09(c: Class<String>) { c.getMethod("d09") }
    fun d10(c: Class<out Any>) { c.getMethod("d10") }
    fun d11(c: Class<Two<String, Foo>>) { c.getMethod("d11") }
    fun d12(c: Class<*>?) { c!!.getMethod("d12") }
    fun d13(c: Class<*>?) { c?.getMethod("d13") }
    fun d14(c: Class<Foo>?) { c!!.getMethod("d14") }
    fun d15(c: Class<Foo>?) { c?.getMethod("d15") }
    fun d16(c: kotlin.reflect.KClass<Foo>) { c.java.getMethod("d16") }
    fun d17(c: kotlin.reflect.KClass<*>) { c.java.getMethod("d17") }
    fun d18(c: kotlin.reflect.KClass<out Foo>) { c.java.getMethod("d18") }
    fun d19(c: Class<Array<Foo>>) { c.getMethod("d19") }
    fun d20(c: Class<Alias>) { c.getMethod("d20") }
    fun <T : Any> d21(c: kotlin.reflect.KClass<T>) { c.java.getMethod("d21") }
    inline fun <reified T> d22() { T::class.java.getMethod("d22") }

    fun e01() { topClass.getMethod("e01") }
    fun e02() { topFor.getMethod("e02") }
    fun e03() { topVar.getMethod("e03") }
    fun e04() { topTyped.getMethod("e04") }
    fun e05() { memberClass.getMethod("e05") }
    fun e06() { memberFor.getMethod("e06") }
    fun e07() { memberVar.getMethod("e07") }
    fun e08() { memberTyped.getMethod("e08") }
    fun e09() { memberNull!!.getMethod("e09") }
    fun e10() { memberNull?.getMethod("e10") }
    fun e11() { memberLate.getMethod("e11") }
    fun e12() { memberGetter.getMethod("e12") }
    fun e13() { memberLazy.getMethod("e13") }
    fun e14() { ctor.getMethod("e14") }
    fun e15() { ctorFoo.getMethod("e15") }
    fun e16() { this.memberFor.getMethod("e16") }
    fun e17() { find().getMethod("e17") }
    fun e18() { findFoo().getMethod("e18") }
    fun e19(m: Method) { m.declaringClass.getMethod("e19") }
    fun e20(m: Method) { m.returnType.getMethod("e20") }
    fun e21() { this.find().getMethod("e21") }
    fun e22() { memberLate = Class.forName("a.b.E22"); memberLate.getMethod("e22") }
    fun find(): Class<*> = Class.forName("a.b.Find")
    fun findFoo(): Class<Foo> = Foo::class.java

    fun f01(n: String) { Class.forName(n).asSubclass(Bar::class.java).getMethod("f01") }
    fun f02(n: String) { val c = Class.forName(n).asSubclass(Bar::class.java); c.getMethod("f02") }
    fun f03(n: String) { (Class.forName(n) as Class<Bar>).getMethod("f03") }
    fun f04(n: String) { val c = Class.forName(n) as Class<Bar>; c.getMethod("f04") }
    fun f05() { val c = Class.forName("a.b.F05") as Class<Bar>; c.getMethod("f05") }
    fun f06(n: String) { val c = Class.forName(n) as Class<out Bar>; c.getMethod("f06") }
    fun f07(n: String) { val c = Class.forName(n) as Class<*>; c.getMethod("f07") }
    fun f08() { val c = Class.forName("a.b.F08").asSubclass(Bar::class.java); c.getMethod("f08") }
    fun f09(o: Any) { (o as Class<*>).getMethod("f09") }
    fun f10(o: Any) { (o as Class<Foo>).getMethod("f10") }
    fun f11(o: Any) { if (o is Class<*>) o.getMethod("f11") }
    fun f12(l: List<Class<*>>) { l[0].getMethod("f12") }
    fun f13(l: List<Class<*>>) { for (c in l) c.getMethod("f13") }
    fun f14(l: List<Class<*>>) { l.forEach { it.getMethod("f14") } }
    fun f15(l: List<Class<out Foo>>) { l.forEach { c -> c.getMethod("f15") } }
    fun f16(b: Boolean) { (if (b) Foo::class.java else Bar::class.java).getMethod("f16") }
    fun f17(c: Class<*>) { c.superclass.getMethod("f17") }
    fun f18(c: Class<*>) { val s: Class<*>? = c.superclass; s?.getMethod("f18") }
    fun f19(c: Class<*>) { var k: Class<*>? = c; while (k != null) { k.getMethod("f19"); k = k.superclass } }
    fun f20() { val c: Class<*>; c = Class.forName("a.b.F20"); c.getMethod("f20") }
}
