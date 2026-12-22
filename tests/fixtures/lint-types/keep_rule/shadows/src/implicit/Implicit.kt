package implicit

import java.lang.reflect.*
import kotlin.reflect.KClass

open class Foo { fun x() {} }
fun show(methods: Int = 0, fields: Any? = 0, members: Int = 0, declaredMethods: Any? = 0) {}
class Cfg { var methods = 1; var fields = 2; val constructors = listOf<Int>(); fun getMethods() = 1; fun getMethod(s: String) = s; fun getDeclaredField(s: String) = s; fun newInstance() = this; fun forName(s: String) = s }
class Loader : ClassLoader() { override fun loadClass(name: String): Class<*> { Class.forName("a.b.Ld"); return super.loadClass(name) }; fun go() { loadClass("a.b.Ld2").getMethod("ld"); findClass("x").getMethod("ld2") } }

class A1 {
    fun a01(c: Cfg) { Class.forName("a.b.A01"); c.methods }
    fun a02(c: Cfg) { Class.forName("a.b.A02"); c.getMethod("x") }
    fun a03(c: Cfg) { c.getMethods(); c.getMethod("a03"); c.getDeclaredField("a03"); c.newInstance(); c.forName("a03") }
    fun a04(c: Cfg) { Class.forName("a.b.A04"); c.newInstance() }
    fun Class<*>.a05() { show(methods = 3) }
    fun Class<*>.a06() { val fields = 3; show(fields = fields) }
    fun Class<*>.a07(cs: List<Class<*>>) { cs.map(Class<*>::getMethods); cs.map(Class<*>::getDeclaredMethods) }
    fun Class<*>.a08(cs: List<Class<*>>) { cs.map { it.methods } }
    fun Class<*>.a09() { fields; methods; declaredFields; constructors; declaredConstructors }
    fun Class<*>.a10() = declaredMethods.map { it.name }
    fun Class<*>.a11() = declaredMethods.firstOrNull { it.name == "a11" }?.invoke(null)
    fun Class<Foo>.a12() = getMethod("a12")
    fun Class<out Foo>.a13() = getMethod("a13").invoke(null)
    fun Class<*>.a14() { with(Cfg()) { methods; fields } }
    fun Cfg.a15(c: Class<*>) { with(c) { methods; fields } }
    fun a16(c: Class<*>) = c.run { methods }
    fun a17(c: Class<*>) = c.let { it.methods.size + it.fields.size }
    fun a18(c: Class<*>) { c.methods.also { println(it) } }
    fun a19(c: Class<*>?) { c?.methods?.forEach { m -> m.invoke(null) } }
    fun a20(c: Class<*>) { for (f in c.declaredFields) f.get(null) }
    fun a21(c: Class<*>) { c.declaredFields.associate { it.name to it.get(null) } }
    fun a22(c: Class<*>) { val fs = c.declaredFields; fs[0].get(null) }
    fun a23(c: Class<*>) { c.declaredConstructors.forEach { it.newInstance() }; c.constructors.single().newInstance() }
    fun a24(c: Class<*>) { c.constructors.first { it.parameterCount == 0 }.newInstance() }
    fun a25(c: Class<*>) { val k = c.constructors.maxByOrNull { it.parameterCount }!!; k.newInstance() }
    fun a26(c: Class<*>) { c.methods.any { it.name == "a26" }; c.methods.none { it.name == "a26" }; c.methods.count { it.name == "x" } }
    fun a27(c: Class<*>) { c.methods.filter { it.name == "a27" }.first().invoke(null) }
    fun a28(c: Class<*>) { c.methods.first { it.name == "a28" && it.returnType == String::class.java }.invoke(null) }
    fun a29(c: Class<*>) { c.methods.first { it.returnType.name == "a29" }.invoke(null) }
    fun a30(c: Class<*>) { c.methods.first { it.declaringClass.name == "a30" }.invoke(null) }
    fun a31(c: Class<*>) { c.fields.first { it.name == "a31" }.get(null); c.fields.first { it.type.name == "a31" }.get(null) }
    fun a32(c: Class<*>) { c.constructors.first { it.name == "a32" }.newInstance() }
    fun a33(c: Class<*>) { c.methods.first { it.name == "a33" }.name; c.methods.first { it.name == "a33b" } }
    fun a34(c: Class<*>) { val m = c.methods.first { it.name == "a34" }; m.isAccessible = true; m.invoke(null, 1) }
    fun a35(c: Class<*>) { c.methods.first { it.name != "a35" }.invoke(null) }
    fun a36(c: Class<*>) { c.methods.first { it.name === "a36" }.invoke(null) }
    fun a37(c: Class<*>) { c.methods.first { it.name == "a" + "37" }.invoke(null) }
    fun a38(c: Class<*>, n: String) { val n2 = "a38"; c.methods.first { it.name == n2 }.invoke(null); c.methods.first { it.name == n }.invoke(null) }
    fun a39(c: Class<*>) { c.methods.first { it.getName() == "a39" }.invoke(null) }
    fun a40(c: Class<*>) { c.methods.first({ it.name == "a40" }).invoke(null) }
    fun a41(c: Class<*>) { c.methods.first { println(); it.name == "a41" }.invoke(null) }
    fun a42(c: Class<*>) { c.methods.find { m: Method -> m.name == "a42" }!!.invoke(null) }
    fun a43(c: Class<*>) { c.methods.singleOrNull { it.name.equals("a43", true) }?.invoke(null) }
    fun a44(c: Class<*>) { c.methods.sortedBy { it.name }.first { it.name == "a44" }.invoke(null) }
    fun a45(c: Class<*>) { c.getMethods().first { it.name == "a45" }.invoke(null); c.getMethods() }
    fun a46(c: Class<*>) { (c.methods + c.declaredMethods).first { it.name == "a46" }.invoke(null) }
    fun a47(c: Class<*>) { c.methods.asSequence().first { it.name == "a47" }.invoke(null) }
    fun a48(c: Class<*>) { c.methods.first { it.name == "a48" }.let { it.invoke(null) } }
    fun a49(c: Class<*>) { c.methods.first { it.name == "a49" }.apply { isAccessible = true }.invoke(null) as String }
    fun a50(c: Class<*>) { try { c.methods.first { it.name == "a50" }.invoke(null) } catch (e: NoSuchElementException) { c.methods.first { it.name == "a50b" }.invoke(null) } }
}
