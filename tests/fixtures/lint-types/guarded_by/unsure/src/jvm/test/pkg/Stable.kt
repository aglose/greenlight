package test.pkg.ov.stable

import androidx.annotation.GuardedBy

interface F { val id: B; @GuardedBy("this") fun size(): Int = 1; @get:GuardedBy("this") val p: Int get() = 1 }
open class A { val id: Pl = Pl(); open fun size() = 1L; open val p: Int get() = 2 }
class Pl { fun build() {} }
class B { @GuardedBy("this") fun build() {} }
interface G { val id: Pl; fun size(): Int; val p: Int }
class Holder(val f: F, var v: F, val any: Any) { val me: F get() = f }
object Single { val f: F = TODO() }
val topF: F = TODO()
abstract class C : F {
    val mem: Any = 1
    val memF: F = this
    fun a(h: Holder) { if (h.f is G) { h.f.run { id.build(); size(); p }; with(h.f) { id.build(); size(); p }; h.f.size(); h.f.p } }
    fun b(h: Holder) { if (h.any is G) { h.any.run { id.build(); size(); p }; with(h.any) { id.build(); size(); p } } }
    fun c() { if (mem is G) { mem.run { id.build(); size(); p }; with(mem) { size() }; mem.apply { p } } }
    fun d() { if (memF is G) { memF.run { id.build(); size(); p }; with(memF) { size() } } }
    fun e() { if (Single.f is G) { Single.f.run { id.build(); size(); p } }; if (Single is G) Single.run { id.build(); size(); p } }
    fun f() { if (topF is G) { topF.run { id.build(); size(); p } } }
    fun g(x: Any) { if (x is G) { x.run { id.build(); size(); p } }; when (x) { is G -> with(x) { id.build(); size(); p } } }
    fun h(h: Holder) { h.f as G; h.f.run { id.build(); size() }; when (h.any) { is G -> h.any.run { id.build(); size() } } }
    fun i(h: Holder) { if (h.any !is G) return; h.any.run { id.build(); size(); p; later { size() } } }
    fun j(x: F?) { (x as? G)?.run { id.build(); size() }; (x as G).run { id.build(); size() }; val y = x; if (y is G) x.run { id.build(); size() } }
    fun k(x: Any) { if (x is F && x is G) { x.run { id; p } }; id.build(); size(); p }
    fun l(h: Holder) { val z = h.f; if (z is G) { z.run { size() } }; if (h.f is G) { val q = h.f; q.run { size(); p; id.build() } } }
}
fun later(b: () -> Unit) {}
fun F.n1() { if (this is G) { id.build(); run { id.build() } }; id.build() }
fun F.n2() { if (this is A) { id.build(); listOf(1).forEach { id.build() } } }
val prop = if (Single.f is G) Single.f.run { size() } else Single.f.size()
class Ini(h: Holder) { val a = if (h.f is G) h.f.size() else 1; init { if (h.f is G) h.f.run { size(); id.build() } } }
