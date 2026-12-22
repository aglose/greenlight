package more

import java.lang.reflect.Method
import kotlin.reflect.KClass

class Foo
interface Gen<T>
open class Base { protected val inherited = Class.forName("a.b.Inherited") }
object Holder { val held = Class.forName("a.b.Held"); @JvmField val jf = Class.forName("a.b.Jf"); lateinit var late: Class<*> }

class More : Base() {
    val pub = Class.forName("a.b.Pub")
    var pubVar: Class<*> = Class.forName("a.b.PubVar")
    internal val inter = Class.forName("a.b.Inter")
    private val priv = Class.forName("a.b.Priv")
    private var privVar: Class<*>? = Class.forName("a.b.PrivVar")
    private var assigned: Class<*>? = null
    private val name = "a.b.Name"
    private var nameVar = "a.b.NameVar"
    val namePub = "a.b.NamePub"
    var namePubVar = "a.b.NamePubVar"
    private val byName = Class.forName(name)
    private val nn: String? = "a.b.Nn"

    fun a01() { pub.getMethod("a01") }
    fun a02() { pubVar.getMethod("a02") }
    fun a03() { inter.getMethod("a03") }
    fun a04() { priv.getMethod("a04") }
    fun a05() { privVar!!.getMethod("a05") }
    fun a06() { privVar?.getMethod("a06") }
    fun a07() { inherited.getMethod("a07") }
    fun a08() { Holder.held.getMethod("a08") }
    fun a09() { Holder.jf.getMethod("a09") }
    fun a10() { Holder.late.getMethod("a10") }
    fun a11() { assigned = Class.forName("a.b.A11") }
    fun a12() { assigned?.getMethod("a12") }
    fun a13() { byName.getMethod("a13") }
    fun a14() { Class.forName(nameVar) }
    fun a15() { Class.forName(namePub) }
    fun a16() { Class.forName(namePubVar) }
    fun a17() { Class.forName(this.name) }
    fun a18(o: More) { Class.forName(o.name) }
    fun a19() { Class.forName(nn!!) }
    fun a20() { Class.forName(nn) }
    fun a21() { val c = priv; c.getMethod("a21") }
    fun a22() { val self = this; self.priv.getMethod("a22") }
    fun a23() { privVar = Class.forName("a.b.A23"); privVar!!.getMethod("a23") }
    fun a24() { privVar = Class.forName("a.b.A24"); privVar?.getMethod("a24") }
    fun a25() { val c = Class.forName("a.b.A25") as Class<Foo>?; c?.getMethod("a25") }

    fun b01() { val c = Class.forName("a.b.B01"); run { c.getMethod("b01") } }
    fun b02() { val c = Class.forName("a.b.B02"); val r = object : Runnable { override fun run() { c.getMethod("b02") } } }
    fun b03() { val c = Class.forName("a.b.B03"); fun g() { c.getMethod("b03") } }
    fun b04() { var c: Class<*>? = null; c = Class.forName("a.b.B04"); c.getMethod("b04") }
    fun b05() { var c: Class<*>? = null; c = Class.forName("a.b.B05"); c?.getMethod("b05") }
    fun b06() { var c: Class<*> = Foo::class.java; c.getMethod("b06"); c = Class.forName("a.b.B06"); c.getMethod("b06b") }
    fun b07() { var c = Foo::class.java; c.getMethod("b07") }
    fun b08() { val c: Class<out Foo> = Foo::class.java; c.getMethod("b08") }
    fun b09() { val c: Class<*> = Foo::class.java; c.getMethod("b09") }
    fun b10() { var c: Class<*>? = Foo::class.java; c!!.getMethod("b10") }
    fun b11() { var c: Class<*>? = Foo::class.java; while (c != null) { c.getMethod("b11"); c = c.superclass } }
    fun b12(n: String) { var c: Class<*>? = null; try { c = Class.forName(n) } catch (e: Exception) {}; c?.getMethod("b12") }
    fun b13() { var c: Class<*>? = null; try { c = Class.forName("a.b.B13") } catch (e: Exception) {}; c!!.getMethod("b13") }
    fun b14() { val c = Class.forName("a.b.B14"); c.getMethod("b14"); val d = Class.forName("a.b.B14d"); d.getMethod("b14d") }
    fun b15() { val c = runCatching { Class.forName("a.b.B15") }.getOrNull(); c?.getMethod("b15") }
    fun b16(l: ClassLoader) { val c = l.loadClass("a.b.B16"); c.getMethod("b16") }
    fun b17() { val c = javaClass.classLoader!!.loadClass("a.b.B17"); c.getMethod("b17") }
    fun b18() { val c = javaClass.classLoader?.loadClass("a.b.B18"); c?.getMethod("b18") }
    fun b19() { val l = Thread.currentThread().contextClassLoader; val c = l.loadClass("a.b.B19"); c.getMethod("b19") }
    fun b20() { ClassLoader.getSystemClassLoader().loadClass("a.b.B20").getMethod("b20").invoke(null) }
    fun b21() { val (c, d) = Foo::class.java to 1; c.getMethod("b21") }
    fun b22(cs: Array<Class<*>>) { cs[0].getMethod("b22"); cs.first().getMethod("b22b") }
    fun b23(p: Class<Foo> = Foo::class.java) { p.getMethod("b23") }
    fun b24(p: Class<*> = Class.forName("a.b.B24")) { p.getMethod("b24") }

    fun c01(k: KClass<*>) { k.members }
    fun c02(k: KClass<*>) { k.members.find { it.name == "x" } }
    fun c03() { Foo::class.members }
    fun c04(k: KClass<*>) { with(k) { members } }
    fun c05(k: KClass<*>) { k.constructors; k.nestedClasses; k.simpleName }
    fun c06(k: KClass<*>) { Foo::class.java.getMethod("c06"); k.members }
    val c07 = Foo::class.members

    fun d01() { Class.forName("a.b.D01").kotlin.members }
    fun d02(c: Class<Foo>) { c.getMethod("d02", *arrayOf()) }
    fun d03(c: Class<Foo>?) { c!!.newInstance() }
    fun d04(o: Any) { o.javaClass.newInstance() }
    fun d05(o: Foo) { o.javaClass.newInstance() }
    fun d06(n: String) { val x = Class.forName(n).newInstance(); (x as Foo).toString() }
    fun d07(n: String): Foo = Class.forName(n).getConstructor().newInstance() as Foo
    fun d08(n: String): Foo { val c = Class.forName(n); val k = c.getDeclaredConstructor(); return k.newInstance() as Foo }
    fun <T> d09(n: String): T = Class.forName(n).getConstructor().newInstance() as T
    fun d10(n: String) = Class.forName(n).getConstructor().newInstance() as? Foo
    fun d11(n: String) = Class.forName(n).getConstructor().newInstance() as Gen<String>
    fun d12(n: String) = Class.forName(n).getConstructor().newInstance() as Runnable
    fun d13(n: String) = Class.forName(n).getConstructor() as Foo
    fun d14(n: String) = (Class.forName(n).getConstructor().newInstance()) as Foo
    fun d15(n: String) = Class.forName(n).getConstructor().newInstance() as List<String>
    fun d16(n: String) = Class.forName(n).getConstructor().newInstance() as android.view.View
    fun d17(n: String) { val x = Class.forName(n).getConstructor().newInstance(); x as Foo }
    fun d18(n: String) { val x = Class.forName(n).getConstructor().newInstance(); (x as Foo); (x as Gen<*>) }
    fun d19(n: String) = Class.forName(n).constructors.first().newInstance() as Foo
    fun d20(n: String) { val x: Foo = Class.forName(n).newInstance() as Foo }
    fun d21(n: String) { val x = Class.forName(n).newInstance() as? Foo ?: return }
    fun d22(n: String) = Class.forName(n).asSubclass(Foo::class.java).newInstance()
    fun d23(n: String) = Class.forName(n).asSubclass(Foo::class.java).getConstructor().newInstance()
    fun d24(n: String) = Class.forName(n)!!.getConstructor().newInstance()
    fun d25(n: String) = Class.forName(n).methods
    fun d26(n: String) = Class.forName(n).fields
    fun d27(n: String) = Class.forName(n).getField("d27").get(null)
    fun d28(n: String) = Class.forName(n).declaredMethods.first { it.name == "d28" }

    fun e01() = Class.forName("a.b.E01").getMethod("e01").invoke(null)
    fun e02() = Class.forName("a.b.E02").getDeclaredConstructor().newInstance()
    fun e03() = Class.forName("a.b.E03").declaredFields
    fun e04() = Class.forName("a.b.E04").declaredMethods.first { it.name == "e04" }.invoke(null)
    fun e05() = Class.forName("a.b.E05").newInstance()
    fun e06() = Class.forName("android.app.Foo").newInstance()
    fun e07() = Class.forName("android.app.Foo").getDeclaredMethod("e07").invoke(null)
    fun e08() = Class.forName(Foo::class.java.name).newInstance()
    fun e09() = Class.forName(Foo::class.qualifiedName!!).newInstance()
    fun e10() = Class.forName(Foo::class.qualifiedName).newInstance()
    fun e11() { val c = Foo::class; c.java.getMethod("e11") }
    fun e12() { val c: KClass<out Foo> = Foo::class; c.java.getMethod("e12") }
    fun e13(c: Class<Foo>) { c.kotlin.java.getMethod("e13") }
    fun e14(c: Class<Foo>) { c.also { it.getMethod("e14") } }
    fun e15(c: Class<Foo>) { c.run { getMethod("e15") } }
    fun e16(m: Map<String, Class<out Foo>>) { m["x"]!!.getMethod("e16") }
    fun e17(m: Method) { m.invoke(null); Foo::class.java.getMethod("e17") }
    fun e18(b: Boolean) { val c = if (b) Foo::class.java else More::class.java; c.getMethod("e18") }
    fun e19(b: Boolean) { val c = when { b -> Class.forName("a.b.E19") else -> Class.forName("a.b.E19b") }; c.getMethod("e19") }
}
fun Class<*>.ext() { getMethod("ext") }
fun Class<Foo>.ext2() { getMethod("ext2") }
fun Class<*>.ext3() { this.getMethod("ext3") }
