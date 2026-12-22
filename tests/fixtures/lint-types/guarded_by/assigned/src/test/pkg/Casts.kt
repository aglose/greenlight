package casts

import androidx.annotation.GuardedBy
import kotlin.contracts.*

open class A { open fun f() = 1; @GuardedBy("this") open fun g() = 1; @GuardedBy("this") open val p get() = 1; @GuardedBy("this") fun only() = 1; val o: Any = 1; var v: Any = 1; val n: A? = null }
open class B : A() { @GuardedBy("this") override fun f() = 1; override fun g() = 1; override val p get() = 1; @GuardedBy("this") fun bOnly() = 1; fun ext2() = 1 }
class C : B() { override fun f() = 1; @GuardedBy("this") override fun g() = 1; @GuardedBy("this") fun cOnly() = 1 }
class Z { @GuardedBy("this") fun g() = 1; @GuardedBy("this") val p get() = 1; fun only() = 1; fun bOnly() = 1 }
@GuardedBy("CastsKt.class") fun A.ext2() = 1
@GuardedBy("CastsKt.class") fun Any.bOnly() = 1
fun Any.cOnly() = 1
fun plain(a: A, any: Any, z: Z?, l: List<A>) {
    if (a is B) { a.f(); a.g(); a.p; a.bOnly(); a.ext2(); a.only() }
    if (a !is B) { a.f(); a.g(); a.bOnly(); return }
    a.f(); a.g(); a.bOnly(); a.ext2()
    if (a is C) { a.f(); a.g(); a.cOnly() } else { a.f(); a.g(); a.cOnly() }
    if (any is A && any is Z) { any.g(); any.p; any.only(); any.bOnly() }
    if (any is A) { any.g(); any.p; any.bOnly(); if (any is B) { any.g(); any.p; any.bOnly() } }
    if (any is A || any is Z) { any.bOnly() }
    if (any is B || any is C) { any.g(); any.f(); any.bOnly(); any.cOnly() }
    if (!(any is B)) return
    any.g(); any.f(); any.ext2()
}
fun loops(xs: List<Any>, m: Map<String, Any>) {
    for (x in xs) { if (x !is A) continue; x.g(); x.bOnly(); if (x is B) x.g() }
    xs.forEach { if (it !is A) return@forEach; it.g(); it.p; if (it is B) { it.g(); it.p } }
    xs.filterIsInstance<B>().forEach { it.g(); it.f(); it.bOnly() }
    xs.filter { it is B }.forEach { it.bOnly() }
    m.values.firstOrNull { it is A }?.let { (it as A).g(); it.g(); it.bOnly() }
    for ((k, v) in m) { if (v is B) { v.g(); v.f() } }
    var x: Any = xs[0]
    while (x is A) { x.g(); x = 1; x.bOnly(); x.cOnly() }
    x.bOnly()
    var y: Any = A(); y.g(); y.bOnly(); y = B(); y.g(); y.f(); y.bOnly(); y = Z(); y.g(); y.p
    val c = object { fun run() { y = C() } }
    y.bOnly()
}
fun members(a: A) {
    if (a.o is A) { a.o.g(); a.o.p; a.o.bOnly() }
    if (a.v is A) { a.v.bOnly() }
    if (a.n != null) { a.n.g(); if (a.n is B) { a.n.g(); a.n.f(); a.n.bOnly() } }
    val o = a.o; if (o is B) { a.o.bOnly(); o.f(); o.g(); o.bOnly(); with(o) { f(); g(); bOnly() }; o.apply { f(); g(); bOnly(); ext2() }; o.let { it.f(); it.g(); it.bOnly() } }
    val b = a is B; if (b) { a.f(); a.g(); a.bOnly() }
    val c = o as? B; if (c != null) { o.f(); o.bOnly(); c.f(); c.g() }
    if ((o as? B)?.f() == 1) { o.g(); o.bOnly() }
    when { a is C -> { a.g(); a.f() }; a is B -> { a.g(); a.f() }; else -> { a.g(); a.f() } }
    when (a) { is C -> { a.g(); a.f() }; is B -> { a.g(); a.f(); a.p }; else -> a.g() }
    when (val q = a) { is C -> { q.g(); a.g(); a.f(); q.f() }; is B -> { q.g(); a.g(); a.f(); q.f() } }
    (a as B).f(); a.f(); a.g(); a.bOnly()
}
fun elvis(any: Any?) { val a = any as? A ?: return; a.g(); any.g(); any.p; any.bOnly() }
fun req(any: Any?, a: A) { require(any is A); any.g(); any.bOnly(); check(a is B); a.g(); a.f(); requireNotNull(any); any.p }
@OptIn(ExperimentalContracts::class) fun isB(a: Any?): Boolean { contract { returns(true) implies (a is B) }; return a is B }
@OptIn(ExperimentalContracts::class) fun A.isBB(): Boolean { contract { returns(true) implies (this@isBB is B) }; return this is B }
fun contracts(a: A) { if (isB(a)) { a.f(); a.g(); a.bOnly() }; if (a.isBB()) { a.f(); a.g(); a.p; a.bOnly() } }
fun eq(a: A, b: B, any: Any) { if (a === b) { a.g(); a.f(); a.bOnly() }; if (a == b) { a.f() }; if (any === a) { any.g(); any.bOnly() }; if (any == b) { any.bOnly() } }
fun A.recv() { if (this is B) { f(); g(); p; bOnly(); ext2(); this.f(); this.g(); this.p; this.bOnly() }; f(); g(); p; bOnly(); ext2() }
fun Any.recv2() { this as A; g(); p; bOnly(); this.g(); this.bOnly() }
fun Any.recv3() = when (this) { is C -> { g(); f(); this.g(); cOnly() } is B -> { g(); f(); bOnly(); this.f() } is A -> { g(); f(); bOnly() } else -> bOnly() }
fun Any.recv4() { if (this !is B) return; run { f(); g(); this@recv4.g(); listOf(1).forEach { g(); f(); this.g() } } }
fun generic(l: List<Any>) { fun <T : A> x(t: T) { t.g(); t.p; if (t is B) { t.g(); t.f(); t.bOnly() }; t.bOnly() } }
fun <T> nested(t: T) where T : A, T : Comparable<T> { t.g(); t.ext2(); t.bOnly() }
inline fun <reified T : A> reif(a: Any) { if (a is T) { a.g(); a.bOnly(); a.ext2() }; (a as? T)?.g() }
fun tr(any: Any) { try { any as A; any.g() } catch (e: Exception) { any.bOnly() }; any.bOnly() }
fun late(any: Any) { val f = { if (any is A) { any.g(); any.bOnly() } }; f(); val z = if (any is A) any else return; z.g(); any.g(); z.bOnly() }
fun ints(any: Any) { if (any is Int) any.bOnly(); if (any is String && any.length > 1) any.bOnly(); (any as Int).bOnly() }
