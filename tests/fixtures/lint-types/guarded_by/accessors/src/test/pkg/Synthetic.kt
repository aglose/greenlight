package test.pkg.syn

import androidx.annotation.GuardedBy

class T {
    companion object {
        val lock = Any()
        @JvmStatic @GuardedBy("f()") fun c(v: Double): T = T()
        @JvmStatic fun f(v: Double): T = T()
        @GuardedBy("lock") fun d() = 1
    }
}
class G { val lock = Any(); @GuardedBy("lock") fun h() = 1 }
val g = G()
@get:JvmSynthetic val Double.a1: T get() = T.c(this)
@get:JvmSynthetic val Double.a2: Int get() = g.h()
@get:JvmSynthetic val a3: Int get() = g.h()
val a4: Int @JvmSynthetic get() = g.h()
@JvmSynthetic val a5: Int = g.h()
@get:JvmSynthetic @set:JvmSynthetic var a6: Int get() = g.h(); set(v) { g.h() }
@get:JvmSynthetic val a7: Int get() = T.d()
val Double.b1: T get() = T.c(this)
fun b2() = T.c(1.0)
@get:Deprecated("", level = DeprecationLevel.HIDDEN) val a8: Int get() = g.h()
@Deprecated("", level = DeprecationLevel.HIDDEN) val a9: Int get() = g.h()
@get:JvmName("zz") val b3: Int get() = g.h()
class M {
    @get:JvmSynthetic val a3: Int get() = g.h()
    val a4: Int @JvmSynthetic get() = g.h()
    @JvmSynthetic val a5: Int = g.h()
    @get:JvmSynthetic @set:JvmSynthetic var a6: Int get() = g.h(); set(v) { g.h() }
    @get:Deprecated("", level = DeprecationLevel.HIDDEN) val a8: Int get() = g.h()
    @Deprecated("", level = DeprecationLevel.HIDDEN) val a9: Int get() = g.h()
    @JvmSynthetic fun b() = g.h()
    @Deprecated("", level = DeprecationLevel.HIDDEN) fun c() = g.h()
    @get:JvmName("zz") val b3: Int get() = g.h()
    val u: UInt get() { g.h(); return 1u }
    var u2: UInt get() { g.h(); return 1u } set(v) { g.h() }
    fun u3(u: UInt) = g.h()
    val Int.e: Int get() = g.h()
    inline val i1: Int get() = g.h()
    inline val i2 get() = g.h()
    private inline val i3 get() = g.h()
    @PublishedApi internal val p1 get() = g.h()
    internal val p2 get() = g.h()
    protected val p3 get() = g.h()
    private val p4 get() = g.h()
    companion object { @get:JvmSynthetic val a3: Int get() = g.h(); @JvmStatic @get:JvmSynthetic val a4: Int get() = g.h(); @JvmStatic val a5 get() = g.h(); @JvmStatic val u: UInt get() { g.h(); return 1u }; @JvmStatic fun u2(u: UInt) = g.h() }
}
inline fun <reified R> r1() = g.h()
class RR { inline fun <reified R> r1() = g.h(); inline val <reified R> R.r2 get() = g.h(); private inline fun <reified R> r3() = g.h() }
inline val <reified R> R.r2 get() = g.h()
private inline fun <reified R> r3() = g.h()
interface II { @get:JvmSynthetic val a3: Int get() = g.h(); @JvmSynthetic fun b() = g.h(); fun c(u: UInt) = g.h(); val d: UInt get() { g.h(); return 1u }; private fun e() = g.h() }
object OO { @get:JvmSynthetic val a3: Int get() = g.h(); @JvmSynthetic fun b() = g.h(); fun c(u: UInt) = g.h(); val d: UInt get() { g.h(); return 1u }; @JvmStatic val e: UInt get() { g.h(); return 1u }; @JvmStatic fun f(u: UInt) = g.h() }
@JvmSynthetic val c1: Int get() = g.h()
class N {
    @JvmSynthetic val c1: Int get() = g.h()
    fun f() {
        class L { @get:JvmSynthetic val a: Int get() = g.h(); val b: Int get() = g.h(); var c: Int @JvmSynthetic get() = g.h(); set(v) { g.h() }; @JvmSynthetic fun d() = g.h() }
        object { @get:JvmSynthetic val a: Int get() = g.h(); val b: Int get() = g.h(); @JvmSynthetic fun d() = g.h() }
    }
    val o = object { @get:JvmSynthetic val a: Int get() = g.h(); val b: Int get() = g.h(); @JvmSynthetic fun d() = g.h() }
    fun x() = object { @get:JvmSynthetic var a: Int get() = 1; @JvmSynthetic set(v) { g.h() }; val b: Int get() = 1 }
    @get:JvmSynthetic val d1: Any get() = object { fun f() = g.h(); val z = g.h(); val y = { g.h() } }
    @get:JvmSynthetic @GuardedBy("this") val d2: Int = 1
    @get:JvmSynthetic @GuardedBy("nope") val d3: Int = 1
    @get:JvmSynthetic @set:JvmSynthetic @GuardedBy("this") var d4: Int = 1
    @JvmSynthetic @GuardedBy("this") var d5: Int = 1
    @JvmSynthetic @GuardedBy("nope") private var d6: Int = 1
    @JvmSynthetic @GuardedBy("nope") fun d7() {}
    @get:JvmSynthetic @get:GuardedBy("nope") val d8: Int get() = 1
    fun use() { d2; d3; d4; d4 = 1; d5; d6; d7(); d8; d1 }
}
