package test

import android.content.Context
import android.os.Build
import android.os.Build.VERSION.SDK_INT
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import kotlin.reflect.KProperty

@RequiresSchemaVersion(major = 1, minor = 200) fun need(a: Any? = null) = 1
open class Sp(n: Int = 1)
@JvmInline value class Id(val i: Int)
typealias Uid = Id
class A1(@get:JvmSynthetic val a: Int = need(), @JvmSynthetic val b: Int = need(), @field:JvmSynthetic val c: Int = need(), @set:JvmSynthetic var d: Int = need(), @JvmField @field:JvmSynthetic val e: Int = need(), @get:JvmSynthetic @set:JvmSynthetic var f: Int = need())
class A2(val a: Id = Id(need()), val b: Int = need())
class A3(private val a: UInt = need().toUInt(), internal val b: UInt = need().toUInt(), protected val c: Id = Id(need()), d: Id = Id(need()))
class A4(@Transient val a: Int = need(), @Volatile var b: Int = need(), @JvmField var c: Int = need(), @Deprecated("") val d: Int = need(), @get:Deprecated("", level = DeprecationLevel.HIDDEN) val e: Int = need(), @Deprecated("", level = DeprecationLevel.HIDDEN) val f: Int = need())
data class A5 private constructor(val a: Int = need(), private val b: Int = need())
data class A6(val a: Id = Id(need()), val b: Int = need()) { init { need() } }
class A7 { val a: Id = Id(need()); var b: UInt = need().toUInt(); set(v) { need() }; val c: Id get() = Id(need()); private val d: Id get() = Id(need()); @get:JvmName("ee") val e: Id get() = Id(need()); val f: Id by lazy { Id(need()) }; lateinit var g: String; val h: Uid = Uid(need()); val i: Id? get() = null.also { need() }; var j: Id? = null; set(v) { need() }; val k: List<Id> get() = listOf(Id(need())); val l: Uid get() = Uid(need()) }
class A8 { fun a(i: Id) = need(); fun b(): Id = Id(need()); fun c() = Id(need()); private fun d(i: Id = Id(need())) = need(); fun e(i: Id?) = need(); fun Id.f() = need(); @JvmName("gg") fun g(i: Id) = need(); fun h(i: Id = Id(need()), n: Int = need()) = i; fun i(vararg i: Uid) = need(); suspend fun j(i: Id) = need(); fun k(f: (Id) -> Unit) = need(); fun <T : Id> l(t: T) = need(); companion object { @JvmStatic fun m(i: Id) = need(); @JvmStatic fun n(): Id = Id(need()); @JvmStatic val o: Id get() = Id(need()); @JvmStatic fun p(i: List<Id>) = need(); @JvmStatic fun q(i: Id?) = need(); @JvmStatic fun <T : Id> r(t: T) = need(); @JvmStatic fun s() = Id(need()); @JvmStatic val t get() = Id(need()); @JvmStatic @JvmName("uu") fun u(i: Id) = need(); @JvmStatic val v: Id = Id(need()); @JvmStatic val w = Id(need()); @JvmStatic fun x(i: Uid) = need(); @JvmStatic fun y(i: Uid?) = need(); @JvmStatic fun z(i: kotlin.UInt, vararg n: Int) = need() } }
object B1 { @JvmStatic fun a() = need(); @JvmStatic val b get() = need(); @JvmStatic val c = need(); object C { @JvmStatic fun d() = need() }; @JvmStatic fun e() = object : Sp(need()) { init { need() } } }
class B2 { object C { @JvmStatic fun a() = need() }; companion object N { @JvmStatic fun a() = need(); class O(val a: Int = need()) : Sp(need()) { companion object { @JvmStatic fun b() = need() } }; object P { @JvmStatic fun b() = need() }; @JvmStatic fun c() = run { class Q { fun d() = need() }; need() } } }
interface B3 { companion object { @JvmStatic fun a(n: Int = need()) = need(); @JvmStatic private fun b() = need(); @JvmField val c = need() } }
class B4 { @JvmName("a1") fun a() = need(); companion object { @JvmStatic fun <reified T> b() = need(); @JvmStatic inline fun <reified T> c() = need(); @JvmStatic inline fun <reified T> d(f: () -> T) = need(f()); @JvmStatic operator fun invoke() = need(); @JvmStatic infix fun Int.e(o: Int) = need(); @JvmStatic val Int.f get() = need(); @JvmStatic var g: Int get() = need(); set(v) { need() }; @get:JvmStatic val h get() = need(); @set:JvmStatic var i = 1; get() = need(); set(v) { field = need() }; val j @JvmStatic get() = need(); @JvmStatic lateinit var k: String; @JvmStatic val l = listOf(1).map { need() }; @JvmStatic val m by lazy { need() }; @JvmStatic external fun n(); @JvmStatic tailrec fun o(n: Int): Int = if (n > need()) o(need()) else need() } }
sealed interface C1 { data class X(val a: Int = need()) : C1; data object Y : C1 { val b = need() }; enum class Z(val c: Int = need()) : C1 { P, Q(need()) } }
class C2<T : Any>(val a: T, val b: () -> T = { need(); a }, val c: Int = need()) { inner class D(val e: Int = need()) { init { need() } }; constructor(a: T, n: Int = need()) : this(a, { need(); a }) { need() } }
class C3(n: Int) : Sp(need()), Comparable<C3> by object : Comparable<C3> { override fun compareTo(other: C3) = need() } { override fun toString() = "${need()}" }
class C4 : Sp { constructor(n: Int = need()) : super(need()) { need() }; constructor(s: String) : super(need()); init { need() }; val a = need() }
class C5(a: Int = 1) : Sp(a + need()) { constructor(s: String) : this(need()) { need() }; init { need() }; val b = a + need() }
class C6 { init { need() }; constructor(); constructor(n: Int); constructor(s: String) : this() }
class C7(val a: Int) { init { need() }; constructor(s: String) : this(need()); constructor() : this("") }
class C8 { val a = need(); constructor(n: Int) { need() }; constructor(s: String) { need() } }
abstract class C9 protected constructor(val a: Int = need()) { init { need() }; abstract fun f(n: Int = need()): Int }
external fun e3(n: Int = need())
fun interface E4 { fun run(n: Int): Int; companion object { val a = E4 { need() }; @JvmStatic fun b() = E4 { need() } } }
var e5: Int = need(); private set
private val e6 = need()
private val e7 get() = need()
const val e8 = 1
val e9: Int; get() = need()
val f1 = object { val a = need(); fun b() = need(); val c get() = need(); inner class D { val e = need() } }
fun f4(vararg a: Int = intArrayOf(need()), f: Int.() -> Int = { need() }) = f4(need(), f = { need() })
operator fun Int.getValue(t: Any?, p: KProperty<*>) = need()
val f5 by need()
fun f6() { val a by need(); val b: Int by lazy { need() }; val (c, d) = need() to need(); val e: Int; e = need(); lateinit var f: Any; f = need(); println("$a$b$c$d$e$f") }
class F7 { val a: Int; init { a = need() }; var b = 1; init { b = need(); this.b = need() }; fun c() { b = need(); F7().b = need() } }
@RequiresApi(33) class G1(val a: Int = need()) : Sp(need()) { init { need() }; companion object { @JvmStatic fun f() = need() } }
class G2 @RequiresApi(33) constructor(val a: Int = need(), b: Int = need()) : Sp(need()) { init { need() }; constructor() : this(need()) }
class G3 @RequiresSchemaVersion(major = 1, minor = 200) constructor(val a: Int = need(), b: Int = need()) : Sp(need()) { init { need() }; val c = need() }
class G4 @RequiresSchemaVersion(major = 1, minor = 200) constructor(val a: Int = 1) : Sp(need()) { init { need() }; val c = need() }
class G5(val a: Int = 1) : Sp(if (SDK_INT >= 33) need() else need()) { init { if (SDK_INT >= 33) need() else need() }; val c = if (SDK_INT >= 33) need() else need() }
