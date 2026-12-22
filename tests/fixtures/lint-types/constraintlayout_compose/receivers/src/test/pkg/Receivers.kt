package test.pkg.receivers

import androidx.constraintlayout.compose.*
import kotlin.contracts.*

class Refs(val ids: List<Any>) {
    operator fun component1() = ids[0]
    operator fun component2() = ids[1]
}

interface Mine {
    var width: Dimension
    fun createRefsFor(vararg ids: Any): Refs = Refs(ids.toList())
}

object TheMine : Mine {
    override var width: Dimension = Dimension.wrapContent
}

class Holder(val value: Any, var mutable: Any) {
    val computed: Any get() = value
    lateinit var late: Any
}

@OptIn(ExperimentalContracts::class)
fun isMine(any: Any?): Boolean {
    contract { returns(true) implies (any is Mine) }
    return any is Mine
}

fun ConstraintSetScope.chains(h: Holder, n: Holder?) {
    if (h.value is Mine) {
        with(h.value) { val (a, b) = createRefsFor("a") }
        h.value.run { val (a, b) = createRefsFor("a") }
        with(h) { with(value) { val (a, b) = createRefsFor("a") } }
    }
    if (h.mutable is Mine) {
        with(h.mutable) { val (a, b) = createRefsFor("a") }
    }
    if (h.computed is Mine) {
        with(h.computed) { val (a, b) = createRefsFor("a") }
    }
    if (n?.value is Mine) {
        with(n.value) { val (a, b) = createRefsFor("a") }
        n?.value?.run { val (a, b) = createRefsFor("a") }
    }
    h.value as Mine
    h.value.apply { val (a, b) = createRefsFor("a") }
}

fun ConstraintSetScope.aliases(any: Any) {
    val c = any
    if (c is Mine) {
        with(any) { val (a, b) = createRefsFor("a") }
        with(c) { val (a, b) = createRefsFor("a") }
    }
    val d = any
    val e = d
    if (any is Mine) {
        with(e) { val (a, b) = createRefsFor("a") }
    }
}

fun ConstraintSetScope.equality(any: Any, other: Any, mine: Mine) {
    if (any === mine) {
        with(any) { val (a, b) = createRefsFor("a") }
    }
    if (other == mine) {
        with(other) { val (a, b) = createRefsFor("a") }
    }
    when (other) {
        TheMine -> with(other) { val (a, b) = createRefsFor("a") }
        mine -> with(other) { val (a, b) = createRefsFor("a") }
    }
    if (any == TheMine) {
        with(any) { val (a, b) = createRefsFor("a") }
    }
}

fun ConstraintSetScope.contracts(any: Any) {
    if (isMine(any)) {
        with(any) { val (a, b) = createRefsFor("a") }
    }
}

fun ConstraintSetScope.contractsLater(any: Any, h: Holder) {
    if (!isMine(any)) return
    with(any) { val (a, b) = createRefsFor("a") }
}

fun ConstrainScope.width(any: Any, h: Holder, ref: ConstrainedLayoutReference) {
    if (h.value is Mine) with(h.value) {
        width = Dimension.matchParent
        centerTo(ref)
        Unit
    }
    val m = any as? Mine ?: return
    with(any) {
        width = Dimension.matchParent
        centerTo(ref)
        Unit
    }
}

fun ConstraintSetScope.generic(list: List<Any>) {
    list.firstOrNull { it is Mine }?.apply { val (a, b) = createRefsFor("a") }
    (list.first() as? Mine)?.apply { val (a, b) = createRefsFor("a") }
    (list.first() as Mine).apply { val (a, b) = createRefsFor("a") }
    list.first().apply { val (a, b) = createRefsFor("a") }
    list.map { it as Mine }.first().apply { val (a, b) = createRefsFor("a") }
    buildList<Any> { add(1); val (a, b) = createRefsFor("a") }
    buildList { add("a"); val (a, b) = createRefsFor("a") }
    buildString { val (a, b) = createRefsFor("a") }
    StringBuilder().apply { val (a, b) = createRefsFor("a") }
    listOf(TheMine).first().run { val (a, b) = createRefsFor("a") }
    listOf(TheMine, 1).first().run { val (a, b) = createRefsFor("a") }
    listOf<Mine>().firstOrNull()?.run { val (a, b) = createRefsFor("a") }
    (if (list.isEmpty()) TheMine else list).run { val (a, b) = createRefsFor("a") }
    (list as? Mine ?: TheMine).run { val (a, b) = createRefsFor("a") }
    TheMine.run { val (a, b) = createRefsFor("a") }
    Unit.run { val (a, b) = createRefsFor("a") }
    also { val (a, b) = createRefsFor("a") }
    let { val (a, b) = it.createRefsFor("a") }
}

abstract class Screen : Mine {
    fun ConstraintSetScope.build() {
        val (a, b) = createRefsFor("a")
        with(this@Screen) { val (c, d) = createRefsFor("a") }
    }
    fun build(scope: ConstraintSetScope) {
        scope.apply { val (a, b) = createRefsFor("a") }
        scope.let { val (a, b) = createRefsFor("a") }
        scope.also { val (a, b) = it.createRefsFor("a") }
    }
    val set = ConstraintSet {
        val (a, b) = createRefsFor("a")
        width = Dimension.wrapContent
    }
    inner class Item {
        val set = ConstraintSet { val (a, b) = createRefsFor("a") }
        fun f() { val (a, b) = createRefsFor("a") }
    }
}

class Delegating(m: Mine) : Mine by m {
    fun f(scope: ConstraintSetScope) {
        val (a, b) = createRefsFor("a")
        with(scope) { val (c, d) = createRefsFor("a") }
        val (e, f) = scope.createRefsFor("a")
    }
}

fun <T> T.build(scope: ConstraintSetScope) where T : Mine {
    val (a, b) = createRefsFor("a")
    with(scope) { val (c, d) = createRefsFor("a") }
    scope.run { this@build.run { val (c, d) = createRefsFor("a") } }
}

fun nullable(scope: ConstraintSetScope?, any: Any?) {
    scope?.run { val (a, b) = createRefsFor("a") }
    scope?.apply { val (a, b) = createRefsFor("a") }
    val (a, b) = scope?.createRefsFor("a") ?: return
    if (any is ConstraintSetScope) {
        val (c, d) = any.createRefsFor("a")
        with(any) { val (e, f) = createRefsFor("a") }
    }
    val s = any as? ConstraintSetScope ?: return
    s.apply { val (e, f) = createRefsFor("a") }
    any.apply { val (e, f) = createRefsFor("a") }
}

typealias SetBlock = ConstraintSetScope.() -> Unit

val block: SetBlock = { val (a, b) = createRefsFor("a") }
val typed: ConstraintSetScope.(String) -> Unit = { val (a, b) = createRefsFor(it) }
val function = fun ConstraintSetScope.() { val (a, b) = createRefsFor("a") }
fun takes(block: SetBlock) {}
fun <T> takesGeneric(t: T, block: ConstraintSetScope.(T) -> Unit) {}
fun <T> scoped(t: T, block: T.() -> Unit) {}

fun uses(scope: ConstraintSetScope) {
    takes { val (a, b) = createRefsFor("a") }
    takesGeneric("a") { val (a, b) = createRefsFor(it) }
    takesGeneric<Any>("a") { val (a, b) = createRefsFor(it) }
    takesGeneric("a") { id -> val (a, b) = createRefsFor(id) }
    scoped(scope) { val (a, b) = createRefsFor("a") }
    scoped(scope, { val (a, b) = createRefsFor("a") })
    scoped(block = { val (a, b) = createRefsFor("a") }, t = scope)
    scoped<Any>(scope) { val (a, b) = (this as ConstraintSetScope).createRefsFor("a") }
}
