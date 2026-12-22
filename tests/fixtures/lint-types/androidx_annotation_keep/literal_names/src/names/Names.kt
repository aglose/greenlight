package names

import android.annotation.SuppressLint
import kotlin.reflect.KClass

open class Foo { fun x() {} }
class Gen<T>
val KClass<*>.name: String get() = java.name
val KClass<*>.canonicalName: String get() = java.name
fun KClass<*>.getName(): String = java.name
class Named { val name = "a.b.Named"; companion object { const val name2 = "x" } }

class A1 {
    fun a01() { Class.forName(Foo::class.name) }
    fun a02() { Class.forName(Foo::class.getName()) }
    fun a03() { Class.forName(Foo::class.canonicalName) }
    fun a04() { Class.forName(Foo::class.java.name) }
    fun a05() { Class.forName(Foo::class.java.getName()) }
    fun a06() { Class.forName(Foo::class.java.canonicalName) }
    fun a07() { Class.forName(Foo::class.java.canonicalName!!) }
    fun a08() { Class.forName(Foo::class.qualifiedName!!) }
    fun a09() { Class.forName(Foo::class.java.name + "\$Inner") }
    fun a10() { Class.forName(Foo::class.name + "Impl") }
    fun a11() { Class.forName((Foo::class).name) }
    fun a12() { Class.forName((Foo::class.name)) }
    fun a13(n: Named) { Class.forName(n.name) }
    fun a14() { val n = Foo::class.name; Class.forName(n) }
    fun a15() { Class.forName(Foo::class.name).getMethod("a15") }
    fun a16() { Class.forName(Foo::class.java.name).getMethod("a16") }
    fun a17(f: Foo) { Class.forName(f::class.name) }
    fun a18() { Class.forName(String::class.name); Class.forName(Gen::class.name) }
    fun <T : Foo> a19(c: Class<T>) { Class.forName(c.name); Class.forName(c.getName()); Class.forName(c.kotlin.name) }
    @SuppressLint("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") fun b01() { Class.forName("a.b.B01") }
    @Suppress("ReflectionAnnotation") fun b02() { Class.forName("a.b.B02") }
    @Suppress("ReflectionWithoutKeepAnnotations") fun b03() { Class.forName("a.b.B03") }
    @SuppressLint("all") fun b04() { Class.forName("a.b.B04") }
    @Suppress("all") fun b05() { Class.forName("a.b.B05") }
    fun b06() {
        //noinspection ReflectionAnnotation
        Class.forName("a.b.B06")
        //noinspection ReflectionWithoutKeepAnnotations
        Class.forName("a.b.B07")
        // noinspection ReflectionAnnotation,ReflectionWithoutKeepAnnotations
        Class
            .forName("a.b.B08")
        @Suppress("ReflectionAnnotation") Class.forName("a.b.B09")
        @SuppressLint("ReflectionAnnotation") val x = Class.forName("a.b.B10")
        val y = @Suppress("ReflectionAnnotation") Class.forName("a.b.B11")
        val z = Class.forName("a.b.B12") //noinspection ReflectionAnnotation
        x
            //noinspection ReflectionAnnotation
            .getMethod("b13")
    }
    @SuppressLint("ReflectionAnnotation") val b14 = Class.forName("a.b.B14")
    @get:SuppressLint("ReflectionAnnotation") val b15 get() = Class.forName("a.b.B15")
    @field:SuppressLint("ReflectionAnnotation") val b16 = Class.forName("a.b.B16")
    val b17 @SuppressLint("ReflectionAnnotation") get() = Class.forName("a.b.B17")
    @SuppressLint("ReflectionAnnotation") val b18 get() = Class.forName("a.b.B18")
    @get:SuppressLint("ReflectionAnnotation") val b19 = Class.forName("a.b.B19")
    @SuppressLint("ReflectionAnnotation") val b20 by lazy { Class.forName("a.b.B20") }
}
@SuppressLint("ReflectionAnnotation") class A2 @SuppressLint("ReflectionWithoutKeepAnnotations") constructor() { init { Class.forName("a.b.A2") }; val x = Class.forName("a.b.A2x") }
class A3 @SuppressLint("ReflectionAnnotation") constructor(val y: Any? = null) { init { Class.forName("a.b.A3") }; val x = Class.forName("a.b.A3x") }
class A4 { @SuppressLint("ReflectionAnnotation") companion object { val x = Class.forName("a.b.A4"); fun f() { Class.forName("a.b.A4f") } } }
