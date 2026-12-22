package test

import android.os.Build
import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder
import kotlin.properties.Delegates
import kotlin.properties.ReadOnlyProperty
import kotlin.reflect.KProperty

@RequiresSchemaVersion(major = 1, minor = 200) fun n(a: Any? = null) = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun <T> gen(a: T): T = a
@RequiresSchemaVersion(major = 1, minor = 200) infix fun Int.inf(b: Int) = 1
class Del(val a: Int) { @RequiresSchemaVersion(major = 1, minor = 200) operator fun getValue(t: Any?, p: KProperty<*>) = 1; @RequiresSchemaVersion(major = 1, minor = 200) operator fun setValue(t: Any?, p: KProperty<*>, v: Int) {}; @RequiresSchemaVersion(major = 1, minor = 200) operator fun provideDelegate(t: Any?, p: KProperty<*>) = this }
class Op { @RequiresSchemaVersion(major = 1, minor = 200) operator fun get(i: Int) = this; @RequiresSchemaVersion(major = 1, minor = 200) operator fun contains(i: Int) = true; @RequiresSchemaVersion(major = 1, minor = 200) operator fun iterator() = listOf(1).iterator(); @RequiresSchemaVersion(major = 1, minor = 200) operator fun component1() = 1; @RequiresSchemaVersion(major = 1, minor = 200) operator fun compareTo(o: Op) = 1; @RequiresSchemaVersion(major = 1, minor = 200) override fun equals(other: Any?) = true; @RequiresSchemaVersion(major = 1, minor = 200) operator fun not() = true; @RequiresSchemaVersion(major = 1, minor = 200) operator fun inc() = this }

val d1 by Del(n())
var d2 by Del(n(n()))
val d3: Int by lazy(LazyThreadSafetyMode.NONE) { n() }
var d4: Int by Delegates.observable(n()) { _, _, x -> n(x) }
val d5 by ReadOnlyProperty<Any?, Int> { _, _ -> n() }
lateinit var d6: String
val d7 get() = n()
val String.d8 get() = n(this)
var d9 = n(); private set(v) { field = n(v) }
val e1 = fun(a: Int): Int { return n(a) }
val e2 = fun Int.(): Int = n(this)
val e3: (Int) -> Int = { x -> val y = n(x); y }
val e4 = n()::toString
val e5 = ::n
val e6 = n().let(::gen)
val e7 = """a${n()}b${"c${n()}"}"""
val e8 = arrayOf(n(), *arrayOf(n()))
val e9 = n(a = n(a = gen(1)))
class Holder(d: DeviceParameters) {
    val a by lazy { Builder(d) }
    var b by Delegates.notNull<Builder>()
    val c = lazyOf(Builder(d)).value
    val e: Builder = Builder(d); get() { return field.setResponsiveContentInsetEnabled(true) }
    val f by Del(n()); var g by Del(1)
    val h = mapOf("a" to Builder(d), "b" to Builder(d).setResponsiveContentInsetEnabled(false))
    fun i(d: DeviceParameters, x: Builder = Builder(d)) { val y by lazy { Builder(d) }; y.setResponsiveContentInsetEnabled(true); x.build() }
    fun j(d: DeviceParameters) { val z by Del(n()); println(z); fun k(x: Builder = Builder(d), m: Int = n()) = x; k() }
    fun k(d: DeviceParameters) = object : Runnable { val x = Builder(d); override fun run() { x.setResponsiveContentInsetEnabled(true); n() }; init { x.build(); n() } }
    fun l(d: DeviceParameters) { b = Builder(d); b = Builder(d).setResponsiveContentInsetEnabled(true); this.b = Builder(d) }
    fun m(d: DeviceParameters) { "${Builder(d)}"; Builder(d) to n(); listOf(Builder(d))[0].setResponsiveContentInsetEnabled(true); Builder(d)::build; (Builder(d)); Builder(d) as Any; assert(n() > 1) { n() } }
    fun o(d: DeviceParameters) { val x = arrayOfNulls<Builder>(1); x[0] = Builder(d); x[n()] = Builder(d).also { x[0] = it }; x[0]?.setResponsiveContentInsetEnabled(true) }
    fun p(d: DeviceParameters) { for (x in listOf(Builder(d))) x.setResponsiveContentInsetEnabled(true); do { val y = Builder(d); y.setResponsiveContentInsetEnabled(true) } while (n() > 1); while (n() > 1) Builder(d) }
    fun q(d: DeviceParameters) { val (x, y) = Builder(d) to n(); x.setResponsiveContentInsetEnabled(true); val (z) = listOf(Builder(d)); z.build() }
    fun r(d: DeviceParameters) { l@ Builder(d); @Suppress("x") Builder(d); @Suppress("ProtoLayoutPrimaryLayoutResponsive") Builder(d); @Suppress("ProtoLayoutMinSchema") val x = n(); @Suppress("ProtoLayoutMinSchema") n(); x + n() }
    fun s(o: Op) { o[1]; o[1][2]; 1 in o; 1 !in o; for (x in o) {}; val (y) = o; o < o; o >= o; o == o; o != o; !o; var p = o; p++; ++p; 1 inf 2; 1.inf(2); o.get(1); o.contains(1); (o)[n()] }
    fun t(o: Op?) { o?.get(1); o!![1]; o?.let { it[1] }; when (1) { in o!! -> n() }; o.equals(o); o?.equals(o); o?.not(); listOf(o).map { l -> l?.compareTo(o!!) } }
}
@Deprecated("x", ReplaceWith("n()")) fun dep() = n()
object Consts { const val A = 1; val B = n(); @JvmField val C = n(); @JvmStatic val D = n(); @JvmStatic val E get() = n(); @JvmStatic var F = 1; get() = n(); set(v) { field = n() }; @JvmStatic fun G() = n(); @JvmName("hh") fun H() = n(); @JvmOverloads fun I(a: Int = n(), b: Int = n()) = n() }
@JvmInline value class Vc(val a: Int) { fun x() = n(); val y get() = n(); constructor(s: String) : this(n()); companion object { val z = n(); @JvmStatic fun w() = n() } }
interface Itf { fun x() = n(); val y get() = n(); fun z(a: Int = n()); private fun w() = n(); companion object { @JvmStatic fun w() = n(); @JvmField val v = n() } }
suspend fun sus(a: Int = n()) { n(); suspend { n() } }
inline fun <reified T> inl(a: Int = n(), crossinline f: () -> Unit) { n(); f() }
internal fun intr() = n()
private fun priv() = n()
fun Vc.vcx() = n()
fun vcy(a: Vc) = n()
fun res(a: Result<Int>) = n()
fun ui(a: UInt) = n()
fun rv(): Vc = Vc(n())
tailrec fun tr(i: Int): Int = if (i > n()) tr(n()) else n()
operator fun Vc.plus(o: Int) = n()
fun va(vararg a: Int = intArrayOf(n())) = n()
fun lam(f: (Int) -> Int = { n() }) = f(n())
fun multi(): Int { return if (n() > 1) n() else return n() }
fun elv(a: Int?) = a ?: n().takeIf { it > n() } ?: throw Exception("${n()}")
fun lbl() = run l@{ return@l n() }
fun ver() { if (Build.VERSION.SDK_INT >= 33) { val x by Del(n()); println(x) } else { val y by Del(n()) } }
class Prop { var a = 1; var b: Int get() = a; set(v) { a = v }; fun c() { a = n(); b = n(); this.b = n(); Prop().b = n(); a += n(); Consts.F = n(); d2 = n(); d9.plus(n()) } }
