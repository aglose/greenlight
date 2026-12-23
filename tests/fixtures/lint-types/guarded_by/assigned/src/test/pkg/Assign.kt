package assign

import androidx.annotation.GuardedBy
import kotlin.contracts.*

open class A { @GuardedBy("this") open fun g() = 1; @GuardedBy("this") open val p get() = 1; @GuardedBy("this") fun only() = 1; @GuardedBy("this") open var v = 1 }
class B : A() { override fun g() = 1; override val p get() = 1; fun mem() = 1; val memp get() = 1; override var v get() = 1; set(x) {}; operator fun invoke() = 1 }
class C : A() { @GuardedBy("C.class") override fun g() = 1 }
class H { var a: A = B(); val b: A = B(); lateinit var c: A; fun u() { a.g(); b.g(); c = B(); c.g(); a = B(); a.g(); this.a = B(); this.a.g(); b.mem() } }
@GuardedBy("AssignKt.class") fun A.mem() = 1
@GuardedBy("AssignKt.class") fun Any.mem2() = 1
@GuardedBy("AssignKt.class") val A.memp get() = 1
@GuardedBy("AssignKt.class") operator fun A.invoke() = 1
fun mk(): A = B()
fun mkb() = B()
fun <T> id(t: T): T = t
fun v1() { val a: A = B(); a.g(); a.p; a.mem(); a.memp; a.only(); a.v; a.v = 1; a() }
fun v2() { var a: A = B(); a.g(); a.p; a.mem(); a.memp; a.only(); a.v = 1 }
fun v3() { val a: A; a = B(); a.g(); a.mem() }
fun v4() { var a: A = mk(); a.g(); a.mem(); a = B(); a.g(); a.mem(); a = mk(); a.g(); a.mem(); a = C(); a.g(); a.mem() }
fun v5() { var a = mk(); a.g(); a.mem(); a = B(); a.g(); a.mem() }
fun v6() { var a: A? = null; a = B(); a.g(); a.mem(); a?.g(); a!!.g() }
fun v7(b: Boolean) { var a: A = mk(); if (b) a = B(); a.g(); if (b) { a = B(); a.g(); a.mem() } else { a = C(); a.g() }; a.g(); a.mem() }
fun v8() { var a: A = mk(); a = mkb(); a.g(); a.mem(); val c = a; c.g(); c.mem(); id(a).g(); id(a).mem(); listOf(a)[0].g(); a.let { it.g(); it.mem() }; a.apply { g(); mem() }; with(a) { g(); mem(); p; v } }
fun v9() { var a: A = mk(); for (i in 1..2) { a.g(); a = B(); a.g() }; while (true) { a.g(); a.mem(); break } }
fun w1() { var a: A = B(); val f = { a = C() }; a.g(); a.mem(); f(); a.g() }
fun w2() { var a: A = B(); run { a.g(); a.mem() }; listOf(1).forEach { a.g() }; val f = { a.g(); a.mem() } }
fun w3() { val a: A = missing(); a.g(); a.mem(); var b: A = missing(); b.g(); b = missing(); b.mem(); val c: A = B() as A; c.g(); c.mem(); val d: A = mk() as? B ?: C(); d.g(); d.mem() }
fun w4(x: Boolean) { val a: A = if (x) B() else B(); a.g(); a.mem(); val b: A = when { x -> B(); else -> C() }; b.g(); val c: A = run { B() }; c.g(); c.mem(); val d: A = (B()); d.g(); val e: A = B().also { }; e.g(); e.mem(); val f: A = l@ B(); f.g() }
fun w5() { val a: A by lazy { B() }; a.g(); a.mem(); val b: A = object : A() { override fun g() = 1; fun mem() = 1 }; b.g(); b.mem(); val c: Any = B(); c.mem2(); val d: A = B(); val e = d; e.g(); e.mem() }
fun w6(l: List<A>) { val m: List<A> = listOf(B()); m[0].g(); m.first().mem(); for (a in m) a.g(); val n: Iterable<A> = mutableListOf(B()); n.first().g(); n.forEach { it.g(); it.mem() }; val f: () -> A = { B() }; f().g() }
fun w7(a: A = B()) { a.g(); a.mem() }
fun w8(a: A) { var c = a; c = B(); c.g(); c = a; c.g(); var d: Any = a; d.g(); d = 1; d = B(); d.g(); (d).g(); d.let { it.g() } }
fun w9(): A { val a: A = B(); return a.also { it.g(); it.mem() } }
@OptIn(ExperimentalContracts::class) fun isB(a: Any?): Boolean { contract { returns(true) implies (a is B) }; return a is B }
@OptIn(ExperimentalContracts::class) fun mustB(a: Any?) { contract { returns() implies (a is B) } }
fun x1(a: A) { mustB(a); a.g(); a.mem(); a.p; a.memp; with(a) { g(); mem() }; val c = a; c.g(); c.mem(); a.let { it.g(); it.mem() }; a() }
fun x2(a: A, b: B) { if (a == b) { a.g(); a.mem() }; if (a === b) { a.g(); a.mem(); a.let { it.mem(); it.g() } }; if (b == a) a.g(); if (a !== b) return; a.g(); a.mem() }
fun x3(a: A) { if (isB(a)) { a.let { it.g(); it.mem() }; a.memp; id(a).mem(); id(a).g() } else a.mem() }
fun x4(a: A, x: Any) { when (a) { is C -> a.g(); mkb() -> a.g() }; when { a is B && a.g() == 1 -> a.mem() }; if (a !is B || a.g() == 1) a.mem(); a as? B ?: return; a.g(); a.mem() }
fun x5(h: H) { if (h.b is B) { h.b.g(); h.b.mem() }; h.a = B(); h.a.g(); h.a.mem(); if (h.a is B) h.a.g(); val i = h.b; if (i is B) { h.b.g(); h.b.mem() }; val j = h; if (j.b is B) h.b.mem() }
fun x6(a: A?) { if (a is B?) { a?.g(); a?.mem(); a!!.g(); a.mem() }; val s = a?.let { it as B }; if (s != null) { a.g(); a.mem() }; if (a?.p == 1) a.mem() }
fun x7(a: Any) { val t = a is A && a is B; if (t) { a.mem(); a.mem2(); a.g() }; val n = a !is B; if (!n) a.g(); if (n) return; a.g(); a.mem() }
fun x8(a: A) { try { a as B; a.g() } finally { a.g(); a.mem() }; (a as? B)?.let { a.g(); a.mem() }; (a as? B)?.run { a.mem(); g() }; if ((a as? B) == null) return; a.g() }
fun x9(a: A) { fun q() { if (a is B) { a.g(); a.mem() } }; a as B; fun r() { a.g(); a.mem() }; val s = { a.g(); a.mem() }; object { val t = a.g(); fun u() = a.mem() } }
fun y1(xs: Array<A>, a: A) { if (xs[0] is B) { xs[0].g(); xs[0].mem() }; val (p, q) = a to a; if (p is B) { p.g(); p.mem(); q.g() }; for (x in xs) { x as B; x.g(); x.mem() }; for (x in xs) { if (x !is B) break; x.mem() } }
fun <T : A> y2(t: T, a: A) { if (t is B) { t.g(); t.mem() }; if (a is T) a.g(); val b: T = B() as T; b.g(); b.mem(); var c: A = t; c.g(); c = B(); c.mem() }
