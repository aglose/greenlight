package test.pkg.places

import androidx.annotation.GuardedBy
import kotlin.properties.ReadOnlyProperty

annotation class Ann(val v: Int)
open class S(a: Any?) { open val o: Any? = 1; open fun go(a: Int = 1) {} }
fun later(b: () -> Unit) = true
class G { 
    val lock = Any()
    @GuardedBy("lock") fun h() = 1
    @GuardedBy("lock") var x = 0
    @get:GuardedBy("lock") @set:GuardedBy("lock") var y = 0
    @JvmField @GuardedBy("lock") var z = 0
}
val g = G()
val t1 = g.h()
val t2 = { g.h() }
val t3 = object { val a = g.h(); fun b() = g.h(); init { g.h() } }
val t4 by lazy { g.h() }
val t5 get() = g.h()
val t6: () -> Int = fun(): Int { return g.h() }
var t7 = g.y; set(v) { g.y = v; field = g.y }
private val t8 = run { g.h() }
val t9 = Runnable { g.h() }
fun f1(a: Int = g.h(), b: () -> Int = { g.h() }) = g.z
fun <T> f2(t: T) where T : G = t.h()
fun f3(vararg a: Int = intArrayOf(g.h())) { g.x }
suspend fun f4() { g.h(); g.z++; g.y = g.y }
inline fun <reified T> f5(b: () -> T) { g.h(); g.z; b() }
inline fun f6(crossinline b: () -> Unit) { g.h(); later { g.h(); b() } }
tailrec fun f7(a: Int): Int = if (a == g.h()) 1 else f7(g.h())
operator fun G.plus(o: G) = h() + o.h()
infix fun G.with2(o: G) = h()
fun G.f8() = object { fun a() = h(); val b = h() }
val G.f9 get() = h()
var G.f10: Int get() = y; set(v) { y = v + z }
@JvmName("other") fun f11() = g.h()
@JvmOverloads fun f12(a: Int = g.h(), b: Int = g.z) = g.h()
@JvmSynthetic fun f13() = g.h()
@Deprecated("", level = DeprecationLevel.HIDDEN) fun f14() = g.h()
@Deprecated("") fun f15() = g.h()
internal fun f16() = g.h()
@PublishedApi internal fun f17() = g.h()
fun f18(): UInt { g.h(); return 1u }
fun f19(a: UInt) { g.h(); g.z }
fun f20(a: Result<Int>) = g.h()
fun Int.f21() = g.h()
fun f22(): Nothing { g.h(); throw Exception() }
fun f23(a: UInt = g.h().toUInt()) {}
@JvmInline value class V(val i: Int) {
    val a get() = g.h()
    fun b() = g.h()
    constructor(s: String) : this(g.h())
    companion object { fun c() = g.h(); val d = g.h() }
    override fun toString() = "${g.h()}"
}
fun f24(v: V) = g.h()
val f25: V get() { g.h(); return V(1) }
var f26: UInt get() { g.h(); return 1u }
    set(v) { g.h() }
enum class E(val a: Int = g.h()) {
    A(g.h()) { override fun m() = g.h(); val b = g.h() }, B { override fun m() = g.z }, C { override fun m() = 1 };
    abstract fun m(): Int
    val n = g.h()
    val p by lazy { g.h() }
    init { g.h(); later { g.h() } }
}
class K(a: Int = g.h(), val b: Int = g.h(), private var c: Int = g.y) : S(g.h()) {
    override val o = g.h()
    val d = later { g.h() }
    val e = object : Runnable { override fun run() { g.h() }; val f = g.h() }
    lateinit var l: String
    init { g.h(); g.x = 1; val r = object : Runnable { override fun run() { g.h() } } }
    constructor(s: String, t: Int = g.h()) : this(g.h(), g.z) { g.h(); g.z++; later { g.h() }; object { fun a() = g.h() } }
    override fun go(a: Int) { g.h(); super.go(g.h()) }
    fun m() { class L { fun a() = g.h(); val b = g.h() }; fun n() = g.h() }
    val del by ReadOnlyProperty<K, Int> { _, _ -> g.h() }
    val q: Int by lazy(g) { g.h() }
    inner class I(val a: Int = g.h()) { fun b() = g.h(); val c = g.h() }
    companion object : S(g.h()) { val s = g.h(); fun t() = g.h(); @JvmStatic fun u() = g.h(); val v get() = g.h(); @JvmStatic val w get() = g.h() }
    @Ann(1) fun x() = g.h()
    fun finalize() { g.h() }
    operator fun invoke() = g.h()
    override fun equals(other: Any?) = g.h() == 1
}
data class D(val a: Int = g.h()) { val b = g.h(); operator fun component2() = g.h() }
object O : S(g.h()) { val a = g.h(); fun b() = g.h(); init { g.h() }; const val c = 1; val d get() = g.h() }
interface F { val a get() = g.h(); fun b() = g.h(); fun c(a: Int = g.h()); companion object { fun d() = g.h() }; private fun e() = g.h() }
fun interface FI { fun a(b: Int = g.h()): Int; fun c() = g.h() }
sealed class SC { class A : SC() { fun a() = g.h() }; object B : SC() { val b = g.h() }; abstract fun z(a: Int = g.h()) }
abstract class AB { abstract val a: Int; protected abstract fun b(); protected fun c() = g.h(); external fun d(a: Int = g.h()) }
class P : ReadOnlyProperty<Any?, Int> by ReadOnlyProperty({ _, _ -> g.h() })
context(gg: G) fun ctx() = gg.h()
fun main(args: Array<String>) { g.h() }
@Suppress("UNUSED") fun f27() { g.h() }
@Suppress("GuardedBy") fun f28() { g.h() }
@Synchronized fun f29() { synchronized(g.lock) { g.h() }; g.h() }
private suspend inline fun f30(noinline b: suspend () -> Unit) { b(); g.h(); f4() }
fun f31(b: suspend G.() -> Unit) { f31 { h(); this.h(); y } }
