package ann

import androidx.annotation.keep.UsesReflectionToAccessField
import androidx.annotation.keep.UsesReflectionToAccessMethod
import androidx.annotation.keep.UsesReflectionToConstruct
import androidx.annotation.keep.UsesReflectionToAccessMethod as Aliased

const val FOO = "ann.Foo"
const val BAR = "bar"
class Foo { class Nested }
interface Gen<T>

class Ann {
    private val c = Foo::class.java

    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a01")
    fun a01() { c.getMethod("a01").invoke(null) }
    @UsesReflectionToAccessMethod(className = "ann.Foo", methodName = "a02")
    fun a02() { c.getMethod("a02").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "other")
    fun a03() { c.getMethod("a03").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Ann::class, methodName = "a04")
    fun a04() { c.getMethod("a04").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "*")
    fun a05() { c.getMethod("a05").invoke(null) }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "a06")
    fun a06() { c.getMethod("a06").invoke(null) }
    @UsesReflectionToConstruct(classConstant = Foo::class)
    fun a07() { c.getMethod("a07").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a08", parameterTypes = [String::class])
    fun a08() { c.getMethod("a08").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a09", parameterTypes = [String::class])
    fun a09() { c.getMethod("a09", String::class.java).invoke(null, "") }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a10", parameterTypes = [Int::class])
    fun a10() { c.getMethod("a10", Int::class.java).invoke(null, 1) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a11", parameterTypeNames = ["java.lang.String"])
    fun a11() { c.getMethod("a11", String::class.java).invoke(null, "") }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a12", parameterTypes = [])
    fun a12() { c.getMethod("a12").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a13", parameterTypes = [])
    fun a13() { c.getMethod("a13", String::class.java).invoke(null, "") }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a14", returnType = String::class)
    fun a14() { c.getMethod("a14").invoke(null) as String }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a15", returnType = String::class)
    fun a15() { c.getMethod("a15").invoke(null) as Int }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a16", returnType = String::class)
    fun a16() { c.getMethod("a16").invoke(null) }
    @UsesReflectionToAccessMethod(className = FOO, methodName = BAR)
    fun a17() { c.getMethod("bar").invoke(null) }
    @UsesReflectionToAccessMethod(className = FOO, methodName = BAR)
    fun a18() { c.getMethod("a18").invoke(null) }
    @Aliased(classConstant = Foo::class, methodName = "a19")
    fun a19() { c.getMethod("a19").invoke(null) }
    @androidx.annotation.keep.UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a20")
    fun a20() { c.getMethod("a20").invoke(null) }
    @UsesReflectionToAccessMethod(className = "Foo", methodName = "a21")
    fun a21() { c.getMethod("a21").invoke(null) }
    @UsesReflectionToAccessMethod(className = "ann.Foo\$Nested", methodName = "a22")
    fun a22() { Foo.Nested::class.java.getMethod("a22").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo.Nested::class, methodName = "a23")
    fun a23() { Foo.Nested::class.java.getMethod("a23").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Gen::class, methodName = "a24")
    fun a24() { Gen::class.java.getMethod("a24").invoke(null) }
    @UsesReflectionToAccessMethod(className = "", methodName = "a25")
    fun a25() { c.getMethod("a25").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a26a")
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a26b")
    fun a26() { c.getMethod("a26a").invoke(null); c.getMethod("a26b"); c.getMethod("a26c") }
    @UsesReflectionToAccessMethod(classConstant = Foo::class)
    fun a27() { c.getMethod("a27").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a28")
    fun a28(p: Class<*>) { Class.forName(p.name).getMethod("a28").invoke(null) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "a29", parameterTypes = [String::class])
    fun a29() { c.getMethod("a29") }

    @UsesReflectionToConstruct(classConstant = Foo::class)
    fun b01() { c.getConstructor().newInstance() }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypes = [Int::class])
    fun b02() { c.getConstructor().newInstance() }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypes = [Int::class])
    fun b03() { c.getConstructor(Int::class.java).newInstance(1) }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "*")
    fun b04() { c.getConstructor().newInstance() }
    @UsesReflectionToConstruct(classConstant = Ann::class)
    fun b05() { c.getConstructor().newInstance() }
    @UsesReflectionToConstruct(classConstant = Foo::class)
    fun b06() { c.newInstance() }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypes = [Int::class])
    fun b07() { c.constructors }
    @UsesReflectionToConstruct(classConstant = Foo::class, parameterTypes = [Int::class])
    fun b08() { c.getConstructor() }

    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "c01")
    fun c01() { c.getField("c01").get(null) }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "x")
    fun c02() { c.getField("c02").get(null) }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "c03", fieldType = String::class)
    fun c03() { c.getField("c03").get(null) as Int }
    @UsesReflectionToAccessField(classConstant = Foo::class)
    fun c04() { c.declaredFields }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "x")
    fun c05() { c.declaredFields }
    @UsesReflectionToAccessMethod(classConstant = Foo::class)
    fun c06() { c.declaredFields }

    @UsesReflectionToAccessMethod(className = "a.b.D01")
    fun d01() { Class.forName("a.b.D01") }
    @UsesReflectionToAccessMethod(className = "a.b.D02", methodName = "x")
    fun d02() { Class.forName("a.b.D02") }
    @UsesReflectionToConstruct(className = "a.b.D03")
    fun d03() { Class.forName("a.b.D03") }
    @UsesReflectionToAccessField(className = "a.b.D04")
    fun d04() { Class.forName("a.b.D04") }
    @UsesReflectionToAccessMethod(className = "a.b.Other")
    fun d05() { Class.forName("a.b.D05") }
    @UsesReflectionToAccessMethod(className = "a.b.Other")
    fun d06(n: String) { Class.forName(n) }
    @UsesReflectionToAccessField(className = "a.b.Other")
    fun d07(n: String) { Class.forName(n) }
    @UsesReflectionToAccessMethod(className = "a.b.Other", parameterTypes = [Int::class])
    fun d08(n: String) { Class.forName(n) }
    @UsesReflectionToConstruct(className = "a.b.Other")
    fun d09(n: String) { Class.forName(n) }

    @UsesReflectionToAccessMethod(className = "a.b.E01")
    val e01 = Class.forName("a.b.E01")
    @UsesReflectionToAccessMethod(className = "a.b.E02")
    val e02 by lazy { Class.forName("a.b.E02") }
    @UsesReflectionToAccessMethod(className = "a.b.E03")
    val e03 get() = Class.forName("a.b.E03")
    @get:UsesReflectionToAccessMethod(className = "a.b.E04")
    val e04 get() = Class.forName("a.b.E04")
    val e05 @UsesReflectionToAccessMethod(className = "a.b.E05") get() = Class.forName("a.b.E05")
    @field:UsesReflectionToAccessMethod(className = "a.b.E06")
    val e06 = Class.forName("a.b.E06")
    @get:UsesReflectionToAccessMethod(className = "a.b.E07")
    val e07 = Class.forName("a.b.E07")
    @UsesReflectionToAccessMethod(className = "a.b.Other")
    val e08 = Class.forName("a.b.E08")
    @UsesReflectionToAccessMethod(className = "a.b.Other")
    val e09 get() = Class.forName("a.b.E09")

    fun f01() { @UsesReflectionToAccessMethod(className = "a.b.F01") fun g() { Class.forName("a.b.F01") } }
    @UsesReflectionToAccessMethod(className = "a.b.F02")
    fun f02() { fun g() { Class.forName("a.b.F02") } }
    @UsesReflectionToAccessMethod(className = "a.b.F03")
    fun f03() { object : Runnable { override fun run() { Class.forName("a.b.F03") } } }
    fun f04() { @UsesReflectionToAccessMethod(className = "a.b.F04") val x = Class.forName("a.b.F04") }
    @UsesReflectionToAccessMethod(className = "a.b.F05")
    val f05 = object : Runnable { override fun run() { Class.forName("a.b.F05") } }
    fun f06() { val r = @UsesReflectionToAccessMethod(className = "a.b.F06") { Class.forName("a.b.F06") } }
    fun f07(@UsesReflectionToAccessMethod(className = "a.b.F07") p: Int) { Class.forName("a.b.F07") }
}
@UsesReflectionToAccessMethod(className = "a.b.Outer")
class Outer {
    fun a() { Class.forName("a.b.Outer") }
    fun b() { Class.forName("a.b.NotOuter") }
    val c = Class.forName("a.b.Outer")
    class Nested { fun a() { Class.forName("a.b.Outer") } }
    companion object { fun a() { Class.forName("a.b.Outer") } }
    init { Class.forName("a.b.Outer") }
}
class CtorAnn @UsesReflectionToAccessMethod(className = "a.b.Ctor") constructor() { init { Class.forName("a.b.Ctor") }; fun x() { Class.forName("a.b.Ctor") } }
class Sup {
    @Suppress("ReflectionAnnotation") fun a() { Class.forName("a.b.Sup") }
    @Suppress("ReflectionWithoutKeepAnnotations") fun b() { Class.forName("a.b.Sup") }
    @android.annotation.SuppressLint("ReflectionWithoutKeepAnnotations", "ReflectionAnnotation") fun c() { Class.forName("a.b.Sup") }
    fun d() {
        //noinspection ReflectionWithoutKeepAnnotations
        Class.forName("a.b.Sup")
    }
}
