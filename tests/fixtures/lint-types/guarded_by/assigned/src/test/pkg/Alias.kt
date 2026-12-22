package al

import androidx.annotation.GuardedBy

open class A { @GuardedBy("this") open fun g() = 1; @GuardedBy("this") open val p get() = 1; val next: A? = null; private var x: A = this; private val y: A = B(); fun t() { x = B(); x.g(); y.g(); this.x = B(); this.x.g(); val z: A = y; z.g() } ; fun <T> self(): T = TODO(); fun isB() = this is B }
class B : A() { override fun g() = 1; override val p get() = 1; fun mem() = 1; val memp = 1; operator fun invoke() = 1; fun only() = 1 }
class C : A() { override fun g() = 1; fun mem() = 1; val memp = 1 }
sealed interface S { @GuardedBy("this") fun s() = 1 }
class S1 : S { override fun s() = 1; fun mem() = 1 }
class S2 : S { fun mem() = 1 }
@GuardedBy("AliasKt.class") fun A.mem() = 1
@GuardedBy("AliasKt.class") fun S.mem() = 1
@GuardedBy("AliasKt.class") val A.memp get() = 1
@GuardedBy("AliasKt.class") operator fun A.invoke() = 1
fun mk(): A = B()
fun mkn(): A? = B()
fun a1(a: A) { val x = a; if (x is B) { a.g(); a.mem(); x.g(); x.mem() } }
fun a2(a: A) { when (val x = a) { is B -> { a.g(); a.mem(); x.mem() } else -> a.g() } }
fun a3(a: A) { a as? B ?: return; a.g(); a.mem() }
fun a4(a: A) { (a as? B)?.let { a.g(); a.mem(); it.mem() }; (a as? B)?.run { a.g(); a.mem() } }
fun a5(a: A) { if (a as? B != null) { a.g(); a.mem() }; val b = a as? B; if (b != null) { a.g(); a.mem() }; b?.let { a.mem() } }
fun a6(a: A) { val isB = a is B; if (isB) { a.g(); a.mem() }; val n = a !is B; if (!n) a.mem() }
fun a7(a: A) { if (a is B || a is C) { a.g(); a.mem() }; if (a is B && a.mem() == 1) a.g(); if (a !is B || a.mem() == 1) a.g() }
fun a8(a: A) { if (a !is B) return; run { a.g(); a.mem() }; val f = { a.mem() }; fun q() = a.mem() }
fun a9(a: A?) { if (a is B?) { a?.g(); a?.mem() }; if (a is B) a.mem(); a?.mem(); (a as B?)?.g(); a?.mem() }
fun b1(a: A) { check(a is B); a.g(); a.mem() }
fun b2(a: A) { require(a is B) { a.mem() }; a.g(); a.mem() }
fun b3(a: A) { a.let { if (it is B) a.mem(); it.mem() }; a.also { it as B }.mem(); a.also { it as B; a.mem(); it.mem() } }
fun b4(l: List<A>) { for (a in l) { if (a is B) a.mem(); a.mem() }; l.filterIsInstance<B>().forEach { it.mem(); it.g() }; l.filter { it is B }.forEach { it.mem(); it.g() }; l.map { it as B }.forEach { it.mem() }; l.first { it is B }.mem(); l.firstNotNullOf { it as? B }.mem() }
fun b5(a: Any) { a as A; a.g(); a.mem(); a as B; a.g(); a.mem() }
fun b6(s: S) { when (s) { is S1 -> { s.s(); s.mem() } is S2 -> { s.s(); s.mem() } }; s.mem(); if (s is S1) return; s.mem(); s.s() }
fun b7(s: S) { if (s !is S1) { s.s(); s.mem() }; when { s is S1 -> s.mem(); s is S2 -> s.mem() } }
fun b8(a: A) { var x = a; if (x is B) { x.mem(); x = mk(); x.mem() }; while (x !is B) { x.mem(); x = mk() }; x.mem() }
fun b9(a: A) { val x: A = if (a is B) a else B(); x.mem(); val y = if (a is B) a else B(); y.mem(); val z = a as? B ?: a; z.mem(); val w = a as? B ?: B(); w.mem(); val v: A = (a as B); v.mem(); val u = a.apply { this as B; mem(); g() }; u.mem() }
fun c1(a: A) { val b: B = a.self(); b.mem(); val c: A = a.self<B>(); c.mem(); c.g(); a.self<B>().mem(); val (q, r) = Pair(B(), a); q.mem(); r.mem() }
fun c2(a: A) { try { a as B } catch (e: Exception) { a.mem(); return }; a.mem(); a.g() }
fun c3(a: A) { do { a as B } while (false); a.mem() }
fun c4(a: A, f: Boolean) { if (f && a is B) a.mem() else a.mem(); if (f || a is B) a.mem(); if (!(a is B)) return; a.mem() }
fun c5(a: A) { listOf(1).forEach { if (a !is B) return@forEach; a.mem() }; a.mem(); a.next?.let { if (it is B) it.mem(); it.mem() }; if (a.next is B) { a.next.mem(); a.next.g() }; if (a.next is B) a.next?.g() }
fun c6(a: A) { val x: A; if (a is B) x = a else x = C(); x.mem(); val y: A; y = a; y.mem(); val z: Any = a; (z as A).mem(); (z as B).mem() }
fun c7(a: A, o: Any) { if (a == o) a.mem(); if (o is B && a == o) a.mem(); if (o is B && a === o) a.mem(); when (a) { o -> a.mem(); else -> a.g() } }
fun <T : A> c8(t: T, a: A) { t.mem(); if (t is B) { t.mem(); t.g() }; val x: A = t; x.mem(); if (a is B) with(a) { mem(); g(); this.mem() }; if (a is B) a.apply { mem() }.mem(); if (a is B) a.also { }.let { it.mem() } }
fun c9(a: A) { if (a.isB()) a.mem(); var n: A? = mkn(); n = n as? B; n?.mem(); n?.g(); var k: A? = null; k = k ?: B(); k.mem(); var j = mk(); j = if (j is B) j else B(); j.mem(); var i: A? = a; i = i?.next; i?.mem() }
fun d1(a: A) { a(); if (a is B) { a(); a.memp; "${a.memp}${a.mem()}"; a::mem; a::g }; val h = a::mem; (a as? B)?.memp; (a as? B)?.g(); (a as B)(); a() }
val A.d2: Int get() { if (this is B) { mem(); g() }; return mem() }
fun A.d3() { if (this !is B) return; mem(); g(); this.g(); p; memp }
fun A.d4() = when (this) { is B -> mem() + g(); is C -> mem() + g(); else -> mem() + g() }
