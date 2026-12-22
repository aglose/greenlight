package args

import java.lang.reflect.*
class Foo { class Ne; inner class In; object Ob; enum class E { A }; interface I; annotation class An }
sealed interface S { data class A(val a: Int) : S }
class Outer<T> { class N<U>; inner class I }
typealias FA = Foo
typealias Str = String
class Args {
    private val c = Foo::class.java
    fun a01() { Class.forName(className = "a.b.A01") }
    fun a02(l: ClassLoader) { Class.forName("a.b.A02", true, l).getMethod("a02") }
    fun a03() { c.getMethod(/* n */ "a03" /* x */).invoke(null) }
    fun a04() { c.getMethod("a04", *arrayOf<Class<*>>()).invoke(null) }
    fun a05() { c.getMethod("a05", *emptyArray()).invoke(null) }
    fun a06() { val n = arrayOfNulls<Class<*>>(1); c.getMethod("a06", *n).invoke(null) }
    fun a07() { Foo.Ne::class.java.getMethod("a07") }
    fun a08() { Foo.In::class.java.getMethod("a08") }
    fun a09() { Foo.Ob::class.java.getMethod("a09") }
    fun a10() { Foo.Ob.javaClass.getMethod("a10") }
    fun a11() { Foo.E::class.java.getMethod("a11"); Foo.E.A.javaClass.getMethod("a11b") }
    fun a12() { Foo.I::class.java.getMethod("a12"); Foo.An::class.java.getMethod("a12b") }
    fun a13() { S.A::class.java.getMethod("a13") }
    fun a14() { Outer.N::class.java.getMethod("a14"); Outer.I::class.java.getMethod("a14b"); Outer::class.java.getMethod("a14c") }
    fun a15() { FA::class.java.getMethod("a15"); Str::class.java.getMethod("a15b") }
    fun a16() { args.Foo::class.java.getMethod("a16"); args.Foo.Ne::class.java.getMethod("a16b") }
    fun a17() { Foo::class.javaPrimitiveType!!.getMethod("a17") }
    fun a18() { val k = Foo::class.java; k.methods.forEach { m -> if (m.name == "a18") m.invoke(null) } }
    fun a19() { for (m in c.methods) { if (m.name.startsWith("a19")) { m.isAccessible = true; m.invoke(null) } } }
    fun a20() { c.declaredMethods.filter { it.name.startsWith("a20") }.map { it.invoke(null) } }
    fun a21() { c.declaredMethods.filter { "a21" == it.name }.map { it.invoke(null) } }
    fun a22() { val n = "a22"; c.declaredMethods.first { it.name == n }.invoke(null) }
    fun a23(n: String) { c.declaredMethods.first { it.name == n }.invoke(null) }
    fun a24() { c.declaredMethods.first { it.name.equals("a24") }.invoke(null) }
    fun a25() { c.declaredMethods.last { it.name == "a25" }.invoke(null) }
    fun a26() { c.declaredMethods.lastOrNull { it.name == "a26" }?.invoke(null) }
    fun a27() { c.declaredMethods.findLast { it.name == "a27" }?.invoke(null) }
    fun a28() { c.declaredMethods.singleOrNull { it.name == "a28" }?.invoke(null) }
    fun a29() { c.declaredMethods.any { it.name == "a29" } }
    fun a30() { c.declaredMethods.none { it.name == "a30" } }
    fun a31() { c.declaredMethods.count { it.name == "a31" } }
    fun a32() { c.declaredMethods.indexOfFirst { it.name == "a32" } }
    fun a33() { c.declaredMethods.firstNotNullOfOrNull { if (it.name == "a33") it else null } }
    fun a34() { c.declaredMethods.partition { it.name == "a34" } }
    fun a35() { c.declaredMethods.filterNot { it.name == "a35" } }
    fun a36() { c.declaredMethods.associateBy { it.name }["a36"]?.invoke(null) }
    fun a37() { c.declaredMethods.toList().stream().filter { it.name == "a37" }.findFirst().get().invoke(null) }
    fun a38() { java.util.Arrays.stream(c.declaredMethods).filter { it.name == "a38" }.findFirst() }
    fun a39() { c.declaredMethods.run { first { it.name == "a39" } } }
    fun a40() { c.declaredMethods.let { ms -> ms.first { it.name == "a40" } } }
    fun a41() { val ms = c.declaredMethods; ms.first { it.name == "a41" }.invoke(null) }
    fun a42() { val ms = c.declaredMethods; val m = ms.first { it.name == "a42" }; val n = ms.first { it.name == "a42b" }; m.invoke(null); n.invoke(null) }
    fun a43() { c.declaredMethods.first { it.name == "a43" }.first { it.name == "a43b" } }
    fun Method.first(b: (Method) -> Boolean) = this
    fun a44() { c.declaredFields.first { it.name == "a44" }.get(null); c.fields.first { it.name == "a44b" }.get(null) }
    fun a45() { c.declaredFields.first { it.name == "a45" }.type.getMethod("a45b") }
    fun a46() { c.declaredMethods.first { it.returnType.name == "a46" }.invoke(null) }
    fun a47() { c.declaredMethods.first { it.name === "a47" }.invoke(null) }
    fun a48() { c.declaredMethods.first { it.name == "a48" || it.name == "a48b" }.invoke(null) }
    fun a49() { c.declaredMethods.first { it.getName() == "a49" }.invoke(null) }
    fun a50() { c.declaredMethods.first { it?.name == "a50" }.invoke(null) }
    fun a51() { c.declaredMethods.first { it.name!! == "a51" }.invoke(null) }
    fun a52() { c.declaredMethods.first { it.name == ("a52") }.invoke(null) }
    fun a53() { c.declaredMethods.first { println(); it.name == "a53" }.invoke(null) }
    fun a54() { c.declaredMethods.first { /* c */ it.name == "a54" }.invoke(null) }
    fun a55() { c.declaredMethods.first { with(it) { name == "a55" } }.invoke(null) }
    fun a56() { c.declaredMethods.first { it.toString() == "a56" }.invoke(null) }
    fun a57() { c.declaredMethods.first { c.name == "a57" }.invoke(null) }
    fun a58(o: Method) { c.declaredMethods.first { o.name == "a58" }.invoke(null) }
    fun a59() { c.declaredMethods.first { it.name == "" }.invoke(null) }
    fun a60() { c.declaredMethods.first { it.name == "*" }.invoke(null) }
    fun a61() { c.declaredMethods.first { it.name == null }.invoke(null) }
    fun a62() { c.declaredMethods.first { it.name == 'c'.toString() }.invoke(null) }
    fun a63() { c.declaredMethods.first { m: Method -> m.name == "a63" }.invoke(null) }
    fun a64() { c.declaredMethods.first lab@{ it.name == "a64" }.invoke(null) }
    fun a65() { c.declaredMethods.first({ it.name == "a65" }).invoke(null) }
    fun a66() { c.declaredMethods.first(byName("a66")).invoke(null) }
    fun byName(n: String) = { m: Method -> m.name == n }
    fun a67() { c.declaredMethods.firstOrNull { it.name == "a67" } ?: error("") }
    fun a68() { (c.declaredMethods.firstOrNull { it.name == "a68" } ?: return).invoke(null) }
    fun a69() { c.declaredMethods.firstOrNull { it.name == "a69" }!!.invoke(null) }
    fun a70() { c.declaredMethods.filter { it.name == "a70" }.first().invoke(null) }
    fun a71() { c.declaredMethods.filter { it.name == "a71" }.first { it.parameterCount == 0 }.invoke(null) }
    fun a72() { c.declaredMethods.first { it.parameterCount == 0 && it.name == "a72" }.invoke(null) }
    fun a73() { c.declaredMethods.first { return@first it.name == "a73" }.invoke(null) }
    fun a74() { c.declaredMethods.first { if (true) it.name == "a74" else false }.invoke(null) }
}
