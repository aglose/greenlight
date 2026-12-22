package covered

import androidx.annotation.keep.*
import androidx.annotation.keep.UsesReflectionToConstruct as Ctor
import kotlin.reflect.KClass

typealias Tm = UsesReflectionToAccessMethod
typealias FooA = Foo
class Foo { inner class In; class Ne; companion object }
class Gen<T>
interface Itf
const val N = 3
const val YES = true
val NC = "covered.Foo"
const val FOO = "covered.Foo"
class An {
    private val c = Foo::class.java
    @UsesReflectionToAccessMethod(Foo::class, "", "a01") fun a01() { c.getMethod("a01").invoke(null) }
    @UsesReflectionToAccessMethod(Foo::class, methodName = "a02") fun a02() { c.getMethod("a02").invoke(null) }
    @UsesReflectionToAccessMethod(Foo::class, "", "zz") fun a03() { c.getMethod("a03").invoke(null) }
    @UsesReflectionToAccessMethod(Itf::class, "", "a04") fun a04() { c.getMethod("a04").invoke(null) }
    @UsesReflectionToConstruct(Foo::class) fun a05() { c.getConstructor().newInstance() }
    @UsesReflectionToConstruct(Itf::class) fun a06() { c.getConstructor().newInstance() }
    @UsesReflectionToAccessField(Foo::class, "", "a07") fun a07() { c.getField("a07").get(null) }
    @UsesReflectionToAccessField(Foo::class, "", "zz") fun a08() { c.getField("a08").get(null) }
    @Tm(classConstant = Foo::class, methodName = "a09") fun a09() { c.getMethod("a09").invoke(null) }
    @Tm(classConstant = Foo::class, methodName = "zz") fun a10() { c.getMethod("a10").invoke(null) }
    @Ctor(classConstant = Foo::class) fun a11() { c.getConstructor().newInstance() }
    @UsesReflectionToAccessMethod(classConstant = FooA::class, methodName = "a12") fun a12() { c.getMethod("a12").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = covered.Foo::class, methodName = "a13") fun a13() { c.getMethod("a13").invoke(null) }
    @UsesReflectionToAccessMethod(className = NC, methodName = "a14") fun a14() { c.getMethod("a14").invoke(null) }
    @UsesReflectionToAccessMethod(className = "covered." + "Foo", methodName = "a15") fun a15() { c.getMethod("a15").invoke(null) }
    @UsesReflectionToAccessMethod(className = "$FOO", methodName = "a16") fun a16() { c.getMethod("a16").invoke(null) }
    @UsesReflectionToAccessMethod(className = if (YES) FOO else "", methodName = "a17") fun a17() { c.getMethod("a17").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a18_$N") fun a18() { c.getMethod("a18_3").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a19", parameterTypes = arrayOf(String::class)) fun a19() { c.getMethod("a19", String::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a20", parameterTypes = arrayOf(Int::class)) fun a20() { c.getMethod("a20", String::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a21", parameterTypes = [Int::class]) fun a21() { c.getMethod("a21", Int::class.javaPrimitiveType).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a22", parameterTypes = [Int::class]) fun a22() { c.getMethod("a22", Integer.TYPE).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a23", parameterTypes = [Int::class]) fun a23() { c.getMethod("a23", Int::class.javaObjectType).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a24", parameterTypes = [Foo::class, Itf::class]) fun a24() { c.getMethod("a24", Foo::class.java, Itf::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a25", parameterTypes = [Foo.Ne::class]) fun a25() { c.getMethod("a25", Foo.Ne::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a26", parameterTypes = [FooA::class]) fun a26() { c.getMethod("a26", Foo::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a27", parameterTypes = [Foo::class]) fun a27() { c.getMethod("a27", FooA::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a28", parameterTypes = [Array<String>::class]) fun a28() { c.getMethod("a28", Array<String>::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a29", parameterTypes = [Array<Int>::class]) fun a29() { c.getMethod("a29", Array<String>::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a30", parameterTypes = [List::class]) fun a30() { c.getMethod("a30", List::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a31", parameterTypes = [Any::class]) fun a31() { c.getMethod("a31", Object::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a32", parameterTypes = [IntArray::class]) fun a32() { c.getMethod("a32", IntArray::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a33", parameterTypeNames = ["int"]) fun a33() { c.getMethod("a33", Int::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a34", parameterTypeNames = ["Int"]) fun a34() { c.getMethod("a34", Int::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a35", parameterTypeNames = ["java.lang.Integer"]) fun a35() { c.getMethod("a35", Int::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a36", parameterTypeNames = [FOO]) fun a36() { c.getMethod("a36", Foo::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a37", parameterTypeNames = arrayOf("x")) fun a37() { c.getMethod("a37", Foo::class.java).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a38", returnType = Int::class) fun a38() { c.getMethod("a38").invoke(null) as Int }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a39", returnType = Int::class) fun a39() { c.getMethod("a39").invoke(null) as Int? }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a40", returnType = Int::class) fun a40() { c.getMethod("a40").invoke(null) as Long }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a41", returnTypeName = "int") fun a41() { c.getMethod("a41").invoke(null) as Int }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a42", returnType = List::class) fun a42() { c.getMethod("a42").invoke(null) as List<String> }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a43", returnType = Boolean::class) fun a43() = if (c.getMethod("a43").invoke(null) as Boolean) 1 else 2
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a44", returnType = String::class) fun a44() { c.getMethod("a44").invoke(null) as? Foo }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "a45", fieldType = Int::class) fun a45() { c.getField("a45").get(null) as Int }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "a46", fieldType = Int::class) fun a46() { c.getField("a46").get(null) as Int? }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "a47", fieldTypeName = "x") fun a47() { c.getField("a47").get(null) as Int }
    @UsesReflectionToAccessMethod(classConstant = Gen::class, methodName = "a48") fun a48(g: Class<Gen<String>>) { g.getMethod("a48").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo.In::class, methodName = "a49") fun a49(g: Class<Foo.In>) { g.getMethod("a49").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo.Companion::class, methodName = "a50") fun a50() { Foo.Companion::class.java.getMethod("a50").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a51") fun a51() { Foo.Companion::class.java.getMethod("a51").invoke(null) }
    @UsesReflectionToAccessMethod(className = "covered.Foo\$Ne", methodName = "a52") fun a52() { Class.forName("covered.Foo\$Ne").getMethod("a52").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo.Ne::class, methodName = "a53") fun a53() { Class.forName("covered.Foo\$Ne").getMethod("a53").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a54") fun a54() { Class.forName("covered.Foo").getMethod("a54").invoke(null) }
    @UsesReflectionToAccessMethod(methodName = "a55") fun a55() { c.getMethod("a55").invoke(null) }
    @UsesReflectionToAccessMethod(methodName = "a56") fun a56(n: String) { Class.forName(n).getMethod("a56").invoke(null) }
    @UsesReflectionToAccessMethod(methodName = "zz") fun a57(n: String) { Class.forName(n).getMethod("a57").invoke(null) }
    @UnconditionallyKeep fun a58() { c.getMethod("a58").invoke(null) }
    @UsesReflectionToAccessMethod.Container(UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a59")) fun a59() { c.getMethod("a59").invoke(null) }
    @[UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a60")] fun a60() { c.getMethod("a60").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a61") private inline fun a61() { listOf(1).forEach { c.getMethod("a61").invoke(null) } }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a62", ) fun a62() { c.getMethod("a62").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = `N62`) fun a63() { c.getMethod("zz").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = """a64""") fun a64() { c.getMethod("a64").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "") fun a65() { c.getMethod("a65").invoke(null) }
    @UsesReflectionToConstruct(classConstant = Foo::class) fun a66() { c.declaredConstructors.first { it.parameterCount == 0 }.newInstance() }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypes = [Int::class]) fun a67() { c.declaredConstructors.first { it.parameterCount == 0 }.newInstance() }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypes = []) fun a68() { c.declaredConstructors.first { it.parameterCount == 0 }.newInstance() }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a69", parameterTypes = [String::class]) fun a69() { c.methods.first { it.name == "a69" }.invoke(null, "x") }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a70", parameterTypes = [String::class]) fun a70() { c.methods.first { it.name == "a70" } }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a71", parameterTypes = []) fun a71() { c.methods.first { it.name == "a71" }.invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a72", parameterTypes = [String::class]) fun a72() { c.methods.first { it.name == "a72" }.invoke(null, String::class.java) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a73", parameterTypes = [String::class]) fun a73() { c.methods.first { it.name == "a73" }.invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a74", parameterTypes = [String::class]) fun a74() { c.methods }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a75", parameterTypes = [String::class]) fun a75(a: Array<Class<*>>) { c.getMethod("a75", *a).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a76", parameterTypes = [String::class]) fun a76() { val a = arrayOf(String::class.java); c.getMethod("a76", *a).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a77", parameterTypes = [String::class]) fun a77() { val a = arrayOf(Int::class.java); c.getMethod("a77", *a).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a78", parameterTypes = [String::class]) fun a78(a: Class<*>) { c.getMethod("a78", a).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a79", parameterTypes = [String::class]) fun a79() { val a = String::class.java; c.getMethod("a79", a).invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a80", parameterTypes = [String::class]) fun a80() { c.getMethod("a80", null).invoke(null) }
}
const val N62 = "a63"
