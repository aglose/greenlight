package test.pkg.flows

import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*

class Refs(val ids: List<Any>) {
    operator fun component1() = ids[0]
    operator fun component2() = ids[1]
}

interface Mine {
    fun createRefsFor(vararg ids: Any): Refs = Refs(ids.toList())
}

class MineClass : Mine

sealed interface Sealed
class SealedMine : Sealed, Mine
object SealedOther : Sealed

fun ConstraintSetScope.initializer() {
    val m: Any = MineClass()
    with(m) {
        val (a, b) = createRefsFor("a")
    }
    m.apply {
        val (a, b) = createRefsFor("a")
    }
    var n: Any = 1
    with(n) {
        val (a, b) = createRefsFor("a")
    }
    n = MineClass()
    with(n) {
        val (a, b) = createRefsFor("a")
    }
}

fun ConstraintSetScope.sealedWhen(s: Sealed, any: Any?) {
    when (s) {
        SealedOther -> s.run { val (a, b) = createRefsFor("a") }
        else -> s.run { val (a, b) = createRefsFor("a") }
    }
    s.run { val (a, b) = createRefsFor("a") }
    val t = any as? Mine
    if (t != null) {
        with(any) { val (a, b) = createRefsFor("a") }
        with(t) { val (a, b) = createRefsFor("a") }
    }
    val isMine = any is Mine
    if (isMine) {
        with(any) { val (a, b) = createRefsFor("a") }
    }
    with(any) { val (a, b) = createRefsFor("a") }
}

fun ConstraintSetScope.takes(any: Any?, list: List<Any>) {
    any.takeIf { it is Mine }?.run { val (a, b) = createRefsFor("a") }
    list.filterIsInstance<Mine>().forEach { it.run { val (a, b) = createRefsFor("a") } }
    list.forEach { if (it is Mine) it.run { val (a, b) = createRefsFor("a") } }
    any?.let { if (it !is Mine) return@let; with(it) { val (a, b) = createRefsFor("a") } }
    any?.also { require(it is Mine); with(it) { val (a, b) = createRefsFor("a") } }
    for (x in list) {
        if (x !is Mine) continue
        x.apply { val (a, b) = createRefsFor("a") }
    }
    val m = any as? Mine ?: return
    with(any) { val (a, b) = createRefsFor("a") }
}

fun ConstraintSetScope.loops(p: Any) {
    var any = p
    while (any !is Mine) {
        any = 1
        with(any) { val (a, b) = createRefsFor("a") }
    }
    with(any) { val (a, b) = createRefsFor("a") }
}

fun <T> ConstraintSetScope.bounded(t: T, u: T) where T : Any, T : Mine {
    with(t) { val (a, b) = createRefsFor("a") }
}

fun <T : Any> ConstraintSetScope.unbounded(t: T) {
    with(t) { val (a, b) = createRefsFor("a") }
    if (t is Mine) with(t) { val (a, b) = createRefsFor("a") }
}

inline fun <reified T> ConstraintSetScope.anyBlock(t: T, block: T.() -> Unit) = t.block()

fun ConstraintSetScope.ownScope(any: Any) {
    anyBlock(MineClass()) { val (a, b) = createRefsFor("a") }
    anyBlock(any) { val (a, b) = createRefsFor("a") }
    anyBlock<Any>(MineClass()) { val (a, b) = createRefsFor("a") }
    if (any is Mine) anyBlock(any) { val (a, b) = createRefsFor("a") }
}

fun ConstraintSetScope.labeled(n: Int, any: Any) {
    val (a, b) = createRefsFor(run { if (n > 1) return@run 1; "a" })
    val (c, d) = createRefsFor(run { if (n > 1) return@run "b"; "a" })
    val (e, f) = createRefsFor(run<Any> { "a" })
    val (g, h) = createRefsFor(run { if (n > 1) "a" else 1 })
    val (i, j) = createRefsFor(run x@{ if (n > 1) return@x 1; "a" })
    val (k, l) = createRefsFor(n.let { m -> if (m > 1) return@let any; "a" })
    val (m, o) = createRefsFor(run(fun(): Any { return "a" }))
    val (p, q) = createRefsFor(listOf(1).map { "a" }.first())
    val (r, s) = createRefsFor(listOf(1, 2).map { if (it > 1) return@map 1; "a" }.first())
    val (t, u) = createRefsFor(maxOf("a", "b"))
    val (v, w) = createRefsFor(listOf("a", 1).first())
    val (x, y) = createRefsFor(listOf("a", "b").firstOrNull() ?: 1)
    val (z, aa) = createRefsFor((any as? String) ?: any)
    val (bb, cc) = createRefsFor((any as? String) ?: (any as CharSequence))
    val (dd, ee) = createRefsFor(try { "a" } catch (e: Exception) { 1 })
    val (ff, gg) = createRefsFor(when (n) { 1 -> "a"; 2 -> 'c'; else -> "b" })
    val (hh, ii) = createRefsFor(if (any is String) any else "b")
    val (jj, kk) = createRefsFor(any as? String ?: "b")
    val (ll, mm) = createRefsFor(make())
    val (nn, oo) = createRefsFor(make<String>())
    val (pp, qq) = createRefsFor(if (n > 1) make() else "a")
    val (rr, ss) = createRefsFor(listOf(make()).first())
    val (tt, uu) = createRefsFor(sequenceOf("a").first { it == any })
    val (vv, ww) = createRefsFor(any.toString().takeIf { n > 1 } ?: "b")
}

@Suppress("UNCHECKED_CAST")
fun <T> make(): T = "a" as T

fun ConstraintSetScope.nulls(s: String?, any: Any, cs: CharSequence) {
    if (s == null) {
        val (a, b) = createRefsFor(s!!)
    }
    if (any is Comparable<*> && any is CharSequence) {
        val (a, b) = createRefsFor(any)
    }
    if (any is String && any is Comparable<*>) {
        val (a, b) = createRefsFor(any)
    }
    if (any is Mine && any is CharSequence) {
        val (a, b) = createRefsFor(any)
    }
    if (cs is String) {
        val (a, b) = createRefsFor(cs)
        val (c, d) = createRefsFor(cs.trim())
        val (e, f) = createRefsFor(cs.trim() as CharSequence)
    }
    val (a, b) = createRefsFor(cs.trim())
    val (c, d) = createRefsFor(cs + "a")
    val (e, f) = createRefsFor('c' + "a")
    val (g, h) = createRefsFor(cs.toString() + null)
    val (i, j) = createRefsFor(1.toString() + 1)
    val (k, l) = createRefsFor(Money(1) + "a")
    val (m, n) = createRefsFor(Money(1) - "a")
    val (o, p) = createRefsFor(listOf("a") + "b")
    val (q, r) = createRefsFor("a" * 3)
    val (t, u) = createRefsFor("a" + Money(1))
    val (v, w) = createRefsFor("a"[0])
    val (x, y) = createRefsFor("a" to "b")
    val (z, aa) = createRefsFor("a" in listOf("a"))
    val (bb, cc) = createRefsFor("a" == "b")
}

class Money(val n: Int) {
    operator fun plus(s: String): Any = s
    operator fun minus(s: String): String = s
}

operator fun String.times(n: Int): Any = this

private operator fun CharSequence.plus(s: String): Any = s

fun ConstraintSetScope.references(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, c: ConstrainedLayoutReference) {
    run {
        val v: LayoutReference = createVerticalChain(b, c)
        createHorizontalChain(a, v, c)
        constrain(a) {
            end.linkTo(v.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        val v: LayoutReference = createVerticalChain(b, c)
        createHorizontalChain(a, v, c)
        constrain(a) {
            end.linkTo(c.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        var v: LayoutReference = a
        v = createVerticalChain(b, c)
        createHorizontalChain(a, v, c)
        constrain(a) {
            end.linkTo(c.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        val v: LayoutReference = a
        createHorizontalChain(v, c)
        constrain(v) {
            end.linkTo(c.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        val v: Any = a
        createHorizontalChain(v as LayoutReference, c)
        createHorizontalChain(v, c)
        constrain(v) {
            end.linkTo(c.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        var v: LayoutReference = a
        v.withChainParams(1.dp)
        v = a.withChainParams(1.dp)
        createHorizontalChain(v, c)
        constrain(v) {
            end.linkTo(c.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        var v = a.withChainParams(1.dp)
        v = a
        createHorizontalChain(v, c)
        constrain(v) {
            end.linkTo(c.start, 8.dp)
            Unit
        }
        v.withChainParams(1.dp)
        v = a.withChainParams(1.dp)
        v.withChainParams(1.dp)
        Unit
    }
}
