package fns

import java.lang.reflect.*
import owners.Foo
class Fn {
    @JvmOverloads fun a01(a: Int = 1, b: Int = 2) { Class.forName("a.b.A01") }
    @JvmOverloads fun a02(a: Class<*> = Class.forName("a.b.A02d"), b: Int = 2) { Class.forName("a.b.A02") }
    @Deprecated("x", level = DeprecationLevel.HIDDEN) fun a03() { Class.forName("a.b.A03") }
    @Deprecated("x", level = DeprecationLevel.HIDDEN) val a04 = Class.forName("a.b.A04")
    @Deprecated("x", level = DeprecationLevel.HIDDEN) val a05 get() = Class.forName("a.b.A05")
    @JvmSynthetic fun a06() { Class.forName("a.b.A06") }
    @JvmName("zz") fun a07() { Class.forName("a.b.A07") }
    suspend fun a08() { Class.forName("a.b.A08") }
    inline fun <reified T> a09() { Class.forName("a.b.A09") }
    private fun a10() { Class.forName("a.b.A10") }
    internal fun a11() { Class.forName("a.b.A11") }
    fun a12(u: UInt) { Class.forName("a.b.A12") }
    fun a13(): UInt { Class.forName("a.b.A13"); return 1u }
    fun a14(u: Result<Int>) { Class.forName("a.b.A14") }
    fun String.a15() { Class.forName("a.b.A15") }
    operator fun invoke() { Class.forName("a.b.A16") }
    infix fun a17(x: Int) { Class.forName("a.b.A17") }
    tailrec fun a18(x: Int): Int { Class.forName("a.b.A18"); return if (x == 0) 0 else a18(x - 1) }
    var a19: Class<*>? = null
        get() = field ?: Class.forName("a.b.A19")
        set(v) { field = v ?: Class.forName("a.b.A19s") }
    var a20 = Class.forName("a.b.A20")
        private set
    val a21: Class<*>
        get() { return Class.forName("a.b.A21") }
    @JvmField val a22 = Class.forName("a.b.A22")
    val String.a23 get() = Class.forName("a.b.A23")
    private val a24 = Class.forName("a.b.A24")
    protected val a25 = Class.forName("a.b.A25")
    val a26 by lazy(LazyThreadSafetyMode.PUBLICATION) { Class.forName("a.b.A26") }
    val a27 = object { val x = Class.forName("a.b.A27") }
    val a28 = fun(): Class<*> { return Class.forName("a.b.A28") }
    fun a29() { val x = object { val y = Class.forName("a.b.A29") } }
    fun a30() { class L { init { Class.forName("a.b.A30") } } }
    fun a31() { class L(val x: Class<*> = Class.forName("a.b.A31")) }
    fun a32() { object : Thread(Runnable { Class.forName("a.b.A32") }) {} }
    fun a33() { val x: Class<*> by lazy { Class.forName("a.b.A33") } }
    fun a34() { fun g(c: Class<*> = Class.forName("a.b.A34")) {} }
    fun a35() { val f = suspend { Class.forName("a.b.A35") } }
    fun a36() { fun g() { Foo::class.java.getMethod("a36") }; Class.forName("a.b.A36") }
    fun a37() { class L { fun h() { Foo::class.java.getMethod("a37") } }; Class.forName("a.b.A37") }
    fun a38() { Class.forName("a.b.A38"); class L { fun h() { Class.forName("a.b.A38h") } } }
    fun a39() { class L { fun h() { Class.forName("a.b.A39h") } }; Foo::class.java.getMethod("a39") }
    fun a40() { object : Runnable { override fun run() { Class.forName("a.b.A40") } }; Foo::class.java.getMethod("a40") }
    fun a41() { val o = object { val m = Foo::class.java.getMethod("a41"); fun r() { m.invoke(null) } } }
    fun a42(b: () -> Unit = { Class.forName("a.b.A42") }) { b() }
    fun a43() = object : Runnable { override fun run() { Class.forName("a.b.A43") } }
    fun a44() { var x = Class.forName("a.b.A44"); x = Class.forName("a.b.A44b") }
    @Synchronized fun a45() { Class.forName("a.b.A45") }
    @Throws(Exception::class) fun a46() { Class.forName("a.b.A46") }
    companion object { @JvmStatic fun a47() { Class.forName("a.b.A47") }; @JvmStatic val a48 = Class.forName("a.b.A48"); @JvmStatic val a49 get() = Class.forName("a.b.A49"); lateinit var a50: Class<*>; @JvmStatic @JvmOverloads fun a51(x: Int = 1) { Class.forName("a.b.A51") } }
}
interface If { fun b01() { Class.forName("a.b.B01") }; private fun b02() { Class.forName("a.b.B02") }; val b03 get() = Class.forName("a.b.B03"); companion object { val b04 = Class.forName("a.b.B04"); @JvmField val b05 = Class.forName("a.b.B05"); @JvmStatic fun b06() { Class.forName("a.b.B06") } } }
