package lookups

import java.lang.reflect.Constructor
import java.lang.reflect.Field
import java.lang.reflect.Method

class Foo(val n: Int)
const val KEY = "key"

fun use(m: Any?) {}

class Lookups(private val name: String) {
    private var held: Method? = null
    private val c = Foo::class.java
    private val kept: Method = Foo::class.java.getMethod("kept")
    private val keptInvoked = Foo::class.java.getMethod("keptInvoked").invoke(null)
    private val keptLazy by lazy { Foo::class.java.getMethod("keptLazy") }

    fun a01() { c.getMethod("a01") }
    fun a02() { c.getMethod("a02").invoke(null) }
    fun a03() { val m = c.getMethod("a03"); m.invoke(null) }
    fun a04() { val m = c.getMethod("a04"); m(null) }
    fun a05() { val m = c.getMethod("a05"); m.isAccessible = true; m.invoke(null) }
    fun a06() { val m = c.getMethod("a06"); m.setAccessible(true); m.invoke(null) }
    fun a07() { c.getMethod("a07").apply { isAccessible = true }.invoke(null) }
    fun a08() { c.getMethod("a08").apply { invoke(null) } }
    fun a09() { c.getMethod("a09").also { it.invoke(null) } }
    fun a10() { c.getMethod("a10").let { m -> m.invoke(null) } }
    fun a11() { with(c.getMethod("a11")) { invoke(null) } }
    fun a12() { val m = c.getMethod("a12"); m.invoke(null); m.invoke(this) }
    fun a13() { val m = c.getMethod("a13"); use(m) }
    fun a14() { held = c.getMethod("a14") }
    fun a15() { held = c.getMethod("a15"); held!!.invoke(null) }
    fun a16(): Method = c.getMethod("a16")
    fun a17() = c.getMethod("a17").invoke(null)
    fun a18() = c.getMethod("a18").invoke(null) as String
    fun a19(o: Any) { c.getMethod(name).invoke(o) }
    fun a20(n: String) { c.getMethod(n).invoke(null) }
    fun a21() { c.getMethod(KEY).invoke(null) }
    fun a22() { val m = c.getMethod(KEY + "x", String::class.java, Int::class.java); m.invoke(null, "", 1) }
    fun a23(b: Boolean) { val m = if (b) c.getMethod("a23") else c.getMethod("a23b"); m.invoke(null) }
    fun a24(b: Boolean) { val m = try { c.getMethod("a24") } catch (e: Exception) { null }; m?.invoke(null) }
    fun a25(b: Boolean) { val m = c.getMethod("a25") ?: return; m.invoke(null) }
    fun a26() { try { c.getMethod("a26").invoke(null) } catch (e: Exception) { e.printStackTrace() } }
    fun a27() { val m = c.getMethod("a27")!!; m.invoke(null) }
    fun a28() { val m = c.getMethod("a28") as Method; m.invoke(null) }
    fun a29() { val f = { c.getMethod("a29").invoke(null) }; f() }
    fun a30() { fun g() { c.getMethod("a30").invoke(null) }; g() }
    fun a31() { val m = c.getMethod("a31"); listOf(1).forEach { m.invoke(null) } }
    fun a32() { val m = c.getMethod("a32"); object : Runnable { override fun run() { m.invoke(null) } } }
    fun a33() { val m = c.getMethod("a33"); m.name.length }
    fun a34() { c.getMethod("a34").invoke(null).toString() }
    fun a35() { c.getMethod("a35")?.invoke(null) }
    fun a36() { var m = c.getMethod("a36"); m = c.getMethod("a36b"); m.invoke(null) }
    fun a37() { c.getMethod("") }
    fun a38() { c.getMethod("*") }
    fun a39() { val m: Method; m = c.getMethod("a39"); m.invoke(null) }
    fun a40() { runCatching { c.getMethod("a40").invoke(null) } }
    fun a41() { runCatching { c.getMethod("a41") }.getOrNull()?.invoke(null) }
    fun a42() { val r = c.getMethod("a42").run { invoke(null) } }
    fun a43() { c.getMethod(name = "a43").invoke(null) }
    fun a44() { c.getDeclaredMethod("a44", *arrayOf(String::class.java)).invoke(null) }
    fun a45() { with(c) { getMethod("a45").invoke(null) } }
    fun a46() { val m = c.getMethod("a46"); val n = m; n.invoke(null) }
    fun a47() { c.getMethod("a47").declaringClass.getMethod("a47b") }
    fun a48() { Foo::class.java.run { getMethod("a48") } }
    fun a49(m: Method) { m.invoke(null) }
    fun a50() { val m = (c.getMethod("a50")); (m).invoke(null) }

    fun b01() { c.getField("b01") }
    fun b02() { c.getField("b02").get(null) }
    fun b03() { c.getField("b03").getInt(null) }
    fun b04() { c.getDeclaredField("b04").set(null, 1) }
    fun b05() { val f = c.getDeclaredField("b05"); f.isAccessible = true; f.get(null) }
    fun b06() { val f = c.getDeclaredField("b06"); f[null] }
    fun b07() { val f = c.getDeclaredField("b07"); f[null] = 1 }
    fun b08() = c.getField("b08").get(null) as Int
    fun b09() = c.getField("b09").get(null) as? String
    fun b10(n: String) { c.getField(n).get(null) }
    fun b11() { val f = c.getField("b11"); f.getInt(null); f.get(null) }
    fun b12() { c.getDeclaredField("b12").apply { isAccessible = true }.get(this) }
    fun b13() { c.getDeclaredField("b13").run { isAccessible = true; get(this@Lookups) } }

    fun c01() { c.getConstructor() }
    fun c02() { c.getConstructor().newInstance() }
    fun c03() { c.getDeclaredConstructor(Int::class.java).newInstance(1) }
    fun c04() { val k = c.getDeclaredConstructor(Int::class.java); k.isAccessible = true; k.newInstance(1) }
    fun c05(p: Class<*>) { c.getConstructor(p).newInstance() }
    fun c06() { c.getConstructor().newInstance() as Foo }
    fun c07() { val k = c.getConstructor(); k.newInstance(); k.newInstance() }
    fun c08() { c.newInstance() }
    fun c09() { c.getConstructor().apply { isAccessible = true }.newInstance() }
    fun c10() { c.constructors }
    fun c11() { c.getConstructors() }
    fun c12() { c.constructors.first().newInstance() }
    fun c13() { c.constructors[0].newInstance() }
    fun c14() { c.declaredConstructors.single().newInstance() }
    fun c15() { c.constructors.firstOrNull { it.name == "x" }!!.newInstance() }
    fun c16() { for (k in c.constructors) k.newInstance() }
    fun c17() { c.declaredConstructors.forEach { it.newInstance() } }
    fun c18(p: Class<*>) { p.newInstance() }
    fun c19(p: Class<*>) { p.newInstance() as Foo }
    fun c20(p: Class<*>) { val x = p.newInstance(); x as Foo }
    fun c21(p: Class<*>) { val x = p.getConstructor().newInstance(); (x as Foo).n }
    fun c22(p: Class<*>) { p.getConstructor().newInstance() as Foo }
    fun c23(p: Class<*>) { p.getConstructor() as Any }
    fun c24(p: Class<Foo>) { p.newInstance() }
    fun c25(p: Class<*>): Foo = p.newInstance() as Foo
    fun c26(p: Class<*>): Foo { return p.getDeclaredConstructor().newInstance() as Foo }
    fun <T> c27(p: Class<T>): T = p.newInstance()
    fun <T : Foo> c28(p: Class<T>): T = p.newInstance()
    fun c29(p: Class<out Foo>): Foo = p.newInstance()

    fun d01() { c.methods }
    fun d02() { c.getMethods() }
    fun d03() { c.declaredMethods.first { it.name == "d03" } }
    fun d04() { c.declaredMethods.first { it.name == "d04" }.invoke(null) }
    fun d05() { val m = c.declaredMethods.find { it.name == "d05" }; m?.invoke(null) }
    fun d06() { val m = c.declaredMethods.find { m -> m.name == "d06" }; m!!.invoke(null) }
    fun d07() { c.declaredMethods.find { "d07" == it.name } }
    fun d08(n: String) { c.declaredMethods.find { it.name == n } }
    fun d09() { c.declaredMethods.find { it.name == KEY } }
    fun d10() { c.declaredMethods.find { it.name == "d10" && it.parameterCount == 1 } }
    fun d11() { c.declaredMethods.filter { it.name == "d11" } }
    fun d12() { c.declaredMethods.firstOrNull { it.name.startsWith("d12") } }
    fun d13() { c.declaredMethods.forEach { if (it.name == "d13") it.invoke(null) } }
    fun d14() { for (m in c.declaredMethods) { if (m.name == "d14") m.invoke(null) } }
    fun d15() { c.declaredMethods.any { it.name == "d15" } }
    fun d16() { c.declaredMethods.size }
    fun d17() { val ms = c.declaredMethods; ms.first { it.name == "d17" } }
    fun d18() { c.methods.singleOrNull { it.name == "d18" } }
    fun d19() { c.methods.findLast { it.name == "d19" } }
    fun d20() { c.methods.last { it.name == "d20" } }
    fun d21() { c.methods.first { it.getName() == "d21" } }
    fun d22() { c.methods.first { it.name === "d22" } }
    fun d23() { c.methods.first { it.name.equals("d23") } }
    fun d24() { c.methods.first { x -> val y = 1; x.name == "d24" } }
    fun d25() { c.getDeclaredMethods().first { it.name == "d25" } }
    fun d26() { c.methods.asList().first { it.name == "d26" } }
    fun d27() { c.methods.first { (it.name) == "d27" }.apply { isAccessible = true }.invoke(null) }
    fun d28() { c.methods[0].invoke(null) }

    fun e01() { c.fields }
    fun e02() { c.declaredFields.first { it.name == "e02" } }
    fun e03() { c.declaredFields.first { it.name == "e03" }.get(null) }
    fun e04() { c.declaredFields.forEach { it.get(null) } }
    fun e05() { for (f in c.declaredFields) f.get(null) }
    fun e06() { c.fields.map { it.name } }

    fun g01() { c.getMethod("g01"); c.getMethod("g01b") }
    fun g02() { c.getMethod("g02"); c.getField("g02f"); c.getConstructor() }
    fun g03() { Class.forName("a.b.G03"); c.getMethod("g03") }
    fun g04(l: ClassLoader) { l.loadClass("a.b.G04") }
    fun g05() { c.getAnnotation(Deprecated::class.java); c.getInterfaces(); c.getResource("x"); c.getEnclosingMethod() }
    fun g06() { c.enclosingMethod; c.enclosingConstructor; c.declaredClasses }
    fun g07() { c.getMethod("g07").also { held = it } }
    init { c.getMethod("init") }
    companion object {
        val K = Foo::class.java.getMethod("K")
        val L = Foo::class.java.getMethod("L").apply { isAccessible = true }
        val M by lazy { Foo::class.java.getMethod("M").invoke(null) }
    }
}
val T = Foo::class.java.getMethod("T")
val U = Foo::class.java.getMethod("U").invoke(null)
