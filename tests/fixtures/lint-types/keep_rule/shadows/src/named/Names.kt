package named

import java.lang.Class.forName
import java.lang.reflect.Method
import named.getField as gf
import named.getMethod as gm
import named.plainName as getMethods
import androidx.annotation.keep.UsesReflectionToAccessMethod as Accesses
import androidx.annotation.keep.UsesReflectionToConstruct as Makes

class Foo
typealias Alias = androidx.annotation.keep.UsesReflectionToAccessMethod
typealias Alias2 = androidx.annotation.keep.UsesReflectionToConstruct
typealias Alias3 = androidx.annotation.keep.UsesReflectionToAccessField

fun getField() {}
fun getMethod(s: String) {}
fun plainName() {}
fun show(methods: Int = 0, fields: Int = 0, members: Int = 0, declaredMethods: Int = 0) {}

class B1 {
    fun b01() { Class.forName("a.b.B01"); gf() }
    fun b02() { Class.forName("a.b.B02"); gm("x") }
    fun b03() { Class.forName("a.b.B03"); getMethods() }
    fun Class<*>.b04() { show(methods = 3, fields = 2) }
    fun Class<*>.b05(other: List<Class<*>>) = other.map(Class<*>::getDeclaredMethods)
    fun Class<*>.b06(other: List<Class<*>>) = other.map { methods@ while (true) { break@methods }; 1 }
    fun Class<*>.b07() { val declaredMethods = 3; println(declaredMethods) }
    fun b08(other: List<Class<*>>) { Class.forName("a.b.B08"); other.map(Class<*>::getDeclaredMethods) }
    @Alias(className = "a.b.B09") fun b09() { Class.forName("a.b.B09") }
    @Alias2(className = "a.b.B10") fun b10() { Class.forName("a.b.B10").getConstructor() }
    @Alias3(className = "a.b.B11", fieldName = "f") fun b11() { Class.forName("a.b.B11").getField("f") }
    @Accesses(className = "a.b.B12") fun b12() { Class.forName("a.b.B12") }
    @Makes(className = "a.b.B13") fun b13() { Class.forName("a.b.B13").getConstructor() }
    @Accesses(className = "a.b.Other") fun b14() { Class.forName("a.b.B14") }
    fun b15() { forName("a.b.B15") }
    fun b16() { forName("a.b.B16").getMethod("b16") }
    fun `b 17`() { Class.`forName`("a.b.B17").`getMethod`("b17") }
    fun b18() { java.lang.Class.forName("a.b.B18").getMethod("b18") }
    fun b19() { java.lang.Class.forName("a.b.B19") }
    fun Class<*>.b20() { declaredMethods.size; this.methods.size }
    fun Class<*>.b21(xs: List<Class<*>>) { xs.map(Class<*>::declaredMethods) }
    fun b22() { Class.forName("a.b.B22"); listOf(1).map(::println) ; String::class.members }
}
