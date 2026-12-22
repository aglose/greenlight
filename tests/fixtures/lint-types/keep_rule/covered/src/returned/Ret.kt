package returned

import androidx.annotation.keep.*
import java.lang.reflect.*
class Foo
class Gen<T>
class Ret {
    private val c = Foo::class.java
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a01", returnType = String::class) fun a01() { with(c.getMethod("a01")) { invoke(null) as Int } }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a02", returnType = String::class) fun a02() { c.getMethod("a02").apply { invoke(null) as Int } }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a03", returnType = String::class) fun a03() { c.getMethod("a03").run { (invoke(null)) as Int } }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a04", returnType = String::class) fun a04() { c.getMethod("a04").invoke(null) is Int }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a05", returnType = String::class) fun a05() { c.getMethod("a05").invoke(null) is String }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a06", returnType = String::class) fun a06() { c.getMethod("a06").invoke(null).toString() as Int }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a07", returnType = String::class) fun a07() { (c.getMethod("a07").invoke(null))!! as Int }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a08", returnType = String::class) fun a08() { val r = c.getMethod("a08").invoke(null); r as Int }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a09", returnType = String::class) fun a09() { c.getMethod("a09").invoke(null)?.let { it as Int } }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a10", returnType = String::class) fun a10() { use(c.getMethod("a10").invoke(null)) as Int }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a11", returnType = String::class) fun <T> a11() = c.getMethod("a11").invoke(null) as T
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a12", returnType = String::class) fun <T : Int> a12() = c.getMethod("a12").invoke(null) as T
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a13", returnType = Gen::class) fun a13() = c.getMethod("a13").invoke(null) as Gen<String>
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a14", returnType = Foo::class) fun a14() = c.getMethod("a14").invoke(null) as Foo
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a15", returnType = Foo::class) fun a15() = c.getMethod("a15").invoke(null) as Foo?
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a16", returnType = Foo::class) fun a16() = c.getMethod("a16").invoke(null) as? Foo ?: Foo()
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a17", returnType = Unit::class) fun a17() = c.getMethod("a17").invoke(null) as Unit
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a18", returnType = Unit::class) fun a18() { c.getMethod("a18").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a19", returnType = Any::class) fun a19() { c.getMethod("a19").invoke(null) as Any }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a20", returnType = Map::class) fun a20() { c.getMethod("a20").invoke(null) as Map<String, Int> }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a21", returnType = Array<String>::class) fun a21() { c.getMethod("a21").invoke(null) as Array<String> }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a22", returnType = Array<Int>::class) fun a22() { c.getMethod("a22").invoke(null) as Array<String> }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a23", returnType = IntArray::class) fun a23() { c.getMethod("a23").invoke(null) as IntArray }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a24", returnType = CharSequence::class) fun a24() { c.getMethod("a24").invoke(null) as CharSequence }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a25", returnType = CharSequence::class) fun a25() { c.getMethod("a25").invoke(null) as String }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a26", returnType = String::class) fun a26() { val s: String = c.getMethod("a26").invoke(null) as String; val t = c.getMethod("a26").invoke(null) as Int }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "b01", fieldType = String::class) fun b01() { with(c.getField("b01")) { get(null) as Int } }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "b02", fieldType = String::class) fun b02() { c.getField("b02").get(null) as Foo }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "b03", fieldType = Foo::class) fun b03() { c.getField("b03").get(null) as Foo }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "b04", fieldType = Int::class) fun b04() { c.getField("b04").getInt(null) }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "b05", fieldType = Long::class) fun b05() { c.getField("b05").getInt(null) }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "b06", fieldType = String::class) fun b06() { c.getField("b06").set(null, 1) }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "b07", fieldType = String::class) fun b07() { c.getField("b07").get(null) is Int }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "c01", returnType = String::class) fun c01() { val m = c.getMethod("c01"); m.invoke(null) as String; m.invoke(null) as Int }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "c02", returnType = String::class) fun c02() { val m = c.getMethod("c02"); m.invoke(null) as Int; m.invoke(null) as String }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "c03", returnType = String::class) fun c03() { c.methods.first { it.name == "c03" }.invoke(null) as Int }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "c04", returnType = String::class) fun c04() { with(c.methods.first { it.name == "c04" }) { invoke(null) as Int } }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "c05", parameterTypes = [Int::class]) fun c05() { val m = c.getMethod("c05"); m.invoke(null, 1); m.invoke(null) }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypes = [Int::class]) fun c06() { c.getConstructor(Int::class.java).newInstance(1) }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypes = [Int::class]) fun c07() { c.getConstructor(Long::class.java).newInstance(1L) }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypes = [Int::class]) fun c08() { c.constructors[0].newInstance(1L) }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypes = [Int::class]) fun c09() { c.newInstance() }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypes = []) fun c10() { c.newInstance() }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypeNames = []) fun c11() { c.newInstance() }
    fun use(a: Any?) = a
}
