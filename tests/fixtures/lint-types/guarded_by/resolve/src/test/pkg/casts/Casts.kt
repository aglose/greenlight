package test.pkg.casts

import androidx.annotation.GuardedBy

interface Base {
    @GuardedBy("this") fun f(): Int
    @get:GuardedBy("this") val p: Int
}

open class Impl : Base {
    override fun f() = 1
    override val p = 2
    @GuardedBy("this") var own = 1
}

class Leaf : Impl() {
    override fun f() = 2
    override val p get() = 3
}

class Casts(private val b: Base, var m: Base) {
    fun plain(x: Base) { x.f(); x.p }
    fun isIf(x: Base) { if (x is Impl) { x.f(); x.p } }
    fun isAnd(x: Base) = x is Impl && x.f() == x.p
    fun notIs(x: Base) { if (x !is Impl) return; x.f(); x.p }
    fun notIsOr(x: Base) = x !is Impl || x.f() == x.p
    fun whenIs(x: Base) = when (x) { is Leaf -> x.f(); is Impl -> x.p; else -> x.f() }
    fun whenSubject() = when (val x = b) { is Impl -> x.f(); else -> x.f() }
    fun cast(x: Base) { x as Impl; x.f(); x.p }
    fun safe(x: Base) { (x as? Impl)?.f(); val y = x as? Impl ?: return; y.f(); y.p }
    fun safe2(x: Base) { val y = x as? Impl; if (y != null) { x.f(); x.p } }
    fun req(x: Base) { require(x is Impl); x.f(); x.p }
    fun chk(x: Any?) { check(x is Impl); x.f(); x.p }
    fun member() { if (b is Impl) { b.f(); b.p }; if (m is Impl) { m.f(); m.p } }
    fun local() { var x: Base = Impl(); x.f(); x.p; x = b; x.f(); val y: Base = Impl(); y.f() }
    fun reass(z: Base) { var x = z; if (x is Impl) { x.f(); x = z; x.f() } }
    fun loop(l: List<Any>) { for (x in l) { if (x is Impl) x.f(); if (x !is Base) continue; x.f() } }
    fun elvis(x: Base?) { x ?: return; x.f(); x.p }
    fun lam(x: Base) { if (x is Impl) listOf(1).map { x.f() } }
    fun filt(l: List<Base>) { l.filterIsInstance<Impl>().forEach { it.f(); it.p } }
    fun letc(x: Any) { (x as? Impl)?.let { it.f() }; x.let { if (it is Impl) it.p } }
    fun thisCast(x: Base) = with(x) { if (this is Impl) { f() + p } else f() }
    fun both(x: Base) { if (x is Impl || x is Leaf) { x.f() }; if (x is Impl && x is Leaf) x.f() }
    fun bool(x: Base) { val ok = x is Impl; if (ok) { x.f(); x.p } }
    fun takeIfs(x: Base) { x.takeIf { it is Impl }?.f() }
    fun whenNo(x: Base) = when { x is Impl -> x.f(); x !is Leaf -> x.f(); else -> x.p }
    fun lateif(x: Base) { if (x is Impl) {} else return; x.f() }
    fun tryc(x: Base) { try { x as Impl } catch (e: Exception) { return }; x.f() }
    fun neg(x: Base) { if (!(x is Impl)) return; x.f() }
    fun whileC(z: Base) { var x: Base = z; while (x is Impl) { x.f(); x = z }; x.f() }
}

fun Base.ext() { f(); p; if (this is Impl) { f(); p; this.f() } }
fun <T : Base> gen(x: T) { x.f(); if (x is Impl) x.f() }
fun <T : Impl> gen2(x: T) { x.f(); x.p; x.own }
fun <T> gen3(x: T) where T : Base, T : Runnable { x.f() }
