package test

import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder

open class Sp(n: Int = 1)
class D7 { @JvmSynthetic constructor(n: Int = need()) { need() }; @Deprecated("", level = DeprecationLevel.HIDDEN) constructor(s: String = "${need()}") { need() }; init { need() } }
class D8 { @JvmSynthetic constructor(n: Int = need()) { need() } }
class D9 { @JvmSynthetic constructor(n: Int = need()) { need() }; init { need() } }
class E1 @JvmSynthetic constructor(a: Int = need(), val b: Int) : Sp(need()) { init { need() } }
class E2 @JvmSynthetic constructor(a: Int = need()) { constructor() : this(need()) { need() } }
class E3 { @JvmSynthetic var a = need(); get() = need(); set(v) { field = need() }; @set:JvmSynthetic var b = need(); get() = need(); set(v) { field = need() }; @get:JvmSynthetic var c = need(); get() = need(); set(v) { field = need() }; @field:JvmSynthetic var e = need(); get() = need(); set(v) { field = need() }; var f = need(); @JvmSynthetic get() = need(); @JvmSynthetic set(v) { field = need() } }
class E4 { @Deprecated("", level = DeprecationLevel.HIDDEN) var a = need(); get() = need(); set(v) { field = need() }; @get:Deprecated("", level = DeprecationLevel.HIDDEN) var b = need(); get() = need(); set(v) { field = need() }; var c = need(); @Deprecated("", level = DeprecationLevel.HIDDEN) get() = need(); @Deprecated("", level = DeprecationLevel.HIDDEN) set(v) { field = need() } }
class E5 { companion object { @Deprecated("", level = DeprecationLevel.HIDDEN) @JvmStatic val a = need(); @Deprecated("", level = DeprecationLevel.HIDDEN) @JvmStatic val b get() = need(); @JvmStatic val c @Deprecated("", level = DeprecationLevel.HIDDEN) get() = need(); @JvmStatic @JvmSynthetic fun e() = need(); @JvmSynthetic val f = need(); @JvmStatic @JvmSynthetic val g = need(); @JvmStatic @Deprecated("", level = DeprecationLevel.ERROR) fun h() = need() } }
class E6 { @JvmSynthetic val a by lazy { need() }; @JvmSynthetic val b = object : Sp(need()) { fun f() = need(); init { need() } }; @JvmSynthetic fun c() = object : Sp(need()) { fun f() = need(); init { need() } }; @Deprecated("", level = DeprecationLevel.HIDDEN) fun e() = object : Sp(need()) { fun f() = need(); init { need() } } }
@JvmSynthetic fun f1() = need()
@JvmSynthetic val f2 = need()
@JvmSynthetic val f3 get() = need()
@Deprecated("", level = DeprecationLevel.HIDDEN) fun f4(a: Int = need()) = need()
@Deprecated("", level = DeprecationLevel.HIDDEN) val f5 get() = need()
@SinceKotlin("9.9") class F6(val a: Int = need()) { fun f() = need() }
interface F7 { @Deprecated("", level = DeprecationLevel.HIDDEN) fun f() = need(); @JvmSynthetic fun g() = need(); @JvmSynthetic val h get() = need() }
enum class F8 { @Deprecated("", level = DeprecationLevel.HIDDEN) A { val x = need() }; @JvmSynthetic val y = need() }
class F9 { @JvmName("zz") fun f() = need(); @get:JvmName("yy") val g get() = need(); @JvmField val h = need(); @JvmField @JvmSynthetic val i = need(); lateinit var j: String; private val k = need(); private val l get() = need(); private var m = 1; set(v) { need() }; internal val n get() = need(); protected val o get() = need(); @PublishedApi internal fun p() = need(); inline val q get() = need(); val <reified T> T.r inline get() = need(); inline fun <reified T> s() = need(); private inline fun <reified T> t() = need(); external fun u(a: Int = need()); @Throws(Exception::class) fun v() = need(); operator fun invoke(a: Int = need()) = need(); fun ui(a: UInt) = need(); fun ur() = UInt.MAX_VALUE.also { need() }; val us: UInt get() = 1u.also { need() }; var ut: UInt = 1u.also { need() }; set(v) { need() }; fun UInt.uv() = need(); val UInt.uw get() = need(); suspend fun x() = need(); private suspend fun y() = need(); val z: suspend () -> Unit = { need() } }
class A3 private constructor(val a: Int = need()) : Sp(need()) { init { need() } }
class A4 internal constructor(val a: Int = need()) : Sp(need()) { init { need() } }
class A20 @JvmOverloads constructor(val a: Int = need(), val b: Int = need()) : Sp(need()) { init { need() } }
class A24 @JvmSynthetic constructor(val a: Int = need()) : Sp(need()) { init { need() } }
class A25 @Deprecated("x", level = DeprecationLevel.HIDDEN) constructor(val a: Int = need()) : Sp(need()) { init { need() } }
class A26 @Deprecated("x", level = DeprecationLevel.ERROR) constructor(val a: Int = need()) : Sp(need()) { init { need() } }
class A27 { inner class I(val a: Int = need()) : Sp(need()) { init { need() } }; class N(val a: Int = need()) : Sp(need()) { init { need() } } }
class A48(val a: Int = 1) { companion object N { @JvmStatic val b = need(); @JvmStatic var c = need(); private set; @JvmStatic private fun d() = need(); @JvmStatic internal fun e() = need(); @JvmStatic protected fun f() = need(); @JvmStatic fun Int.g() = need(); @JvmStatic inline fun h(f: () -> Int = { need() }) = need(); @JvmStatic suspend fun i() = need(); @JvmStatic val j by lazy { need() } } }
class A51 { companion object { @JvmStatic fun f() = object : Sp(need()) { init { need() }; val x = need(); fun y() = need() }; @JvmStatic fun g() { class L(val a: Int = need()) : Sp(need()) { init { need() } }; fun m() = need(); val l = { need() } } } }
class A52 { @Deprecated("x", level = DeprecationLevel.HIDDEN) fun f() = need(); @Deprecated("x", level = DeprecationLevel.HIDDEN) val v = need(); @Deprecated("x", level = DeprecationLevel.HIDDEN) val w get() = need(); @JvmSynthetic fun g() = need(); @get:JvmSynthetic val x get() = need(); @SinceKotlin("9.9") fun h() = need(); @JvmSynthetic var y = need() }
@Deprecated("x", level = DeprecationLevel.HIDDEN) class A53(val a: Int = need()) { fun f() = need(); init { need() } }
class A54 { companion object { @Deprecated("x", level = DeprecationLevel.HIDDEN) @JvmStatic fun f() = need(); @JvmStatic @JvmOverloads fun g(a: Int = need(), b: Int = need()) = need(); @JvmOverloads fun h(a: Int = need()) = need() } }
class B4 { @Deprecated("x", level = DeprecationLevel.HIDDEN) fun f(d: DeviceParameters) = Builder(d); @JvmSynthetic fun g(d: DeviceParameters) = Builder(d) }
