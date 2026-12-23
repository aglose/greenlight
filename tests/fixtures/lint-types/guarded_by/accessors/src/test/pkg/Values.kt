package test.pkg.vals

import androidx.annotation.GuardedBy

@JvmInline value class V(@GuardedBy("this") val i: Int) {
    fun a() = i
    fun b() = this.i
    fun c(o: V) = o.i
    val d get() = i
    init { i }
    companion object { fun e(o: V) = o.i }
    class N { fun f(o: V) = o.i }
    fun g() = run { i }
    fun h() { val l = { i }; object { fun q() = i } }
    override fun toString() = "$i"
    fun W.k() = w
    @GuardedBy("V.class") fun m() = 1
    @GuardedBy("this") val n get() = 1
    fun o() { m(); n; this.m(); this.n }
    fun p() { i.let { it }; i + 1; synchronized(this) { i } }
}
@JvmInline value class W(@GuardedBy("W.class") private val w: Any) { fun a() = w; fun b(o: W) = o.w; fun c() { synchronized(w) { w } } }
@JvmInline value class X(@GuardedBy("X.class") internal val x: Any) { fun a() = x; fun b(o: X) = o.x }
@JvmInline value class Y(@field:GuardedBy("Y.class") val y: Any) { fun a() = y; fun b(o: Y) = o.y }
inline class Z(@GuardedBy("Z.class") val z: Any) { fun a() = z; fun b(o: Z) = o.z }
fun a(v: V, x: X, y: Y, z: Z) { v.i; x.x; y.y; z.z; v.m(); v.n; with(v) { i; m(); n }; V(1).i; v?.i }
fun V.b() = i
class Q(val v: V) { fun a() = v.i; @GuardedBy("this") val q: V = v; fun b() { q; q.i; v.i } }
@JvmInline value class P<T>(@GuardedBy("P.class") val p: T) { fun a() = p; fun b(o: P<Int>) = o.p }
fun <T> p(o: P<T>, r: P<Int>) { o.p; r.p }
