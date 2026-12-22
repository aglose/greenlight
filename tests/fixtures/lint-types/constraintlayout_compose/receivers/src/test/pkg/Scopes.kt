package test.pkg.scopes

import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*
import kotlin.contracts.*

class Refs(val ids: List<Any>) {
    operator fun component1() = ids[0]
    operator fun component2() = ids[1]
}

interface Mine {
    var width: Dimension
    val id: Any
    fun createRefsFor(vararg ids: Any): Refs = Refs(ids.toList())
}

open class Base {
    open val id: Any = 1
    open var height: Dimension = Dimension.wrapContent
}

class Child : Base() {
    override val id: String = "a"
}

class Wrapper(val scope: ConstraintSetScope, val mine: Mine, val inner: Any) {
    operator fun ConstraintSetScope.invoke(f: ConstraintSetScope.() -> Unit) = f()
    fun ConstraintSetScope.member() {
        val (a, b) = createRefsFor("a")
        mine.apply {
            val (c, d) = createRefsFor("a")
            scope { val (e, f) = createRefsFor("a") }
            scope.apply { val (e, f) = createRefsFor("a") }
        }
        scope { val (e, f) = createRefsFor("a") }
        inner.apply {
            val (c, d) = createRefsFor("a")
            if (inner is Mine) {
                val (g, h) = createRefsFor("a")
            }
        }
    }
}

inline fun <T, R> T.own(f: T.() -> R): R = f()
fun <T> build(t: T, f: T.() -> Unit) {}
fun <T> make(f: T.() -> Unit): T = TODO()
fun mineDsl(f: Mine.() -> Unit) {}
fun mineDsl2(f: (Mine) -> Unit) {}
fun <T : Mine> bounded(f: T.() -> Unit) {}
@DslMarker annotation class Dsl
fun dsl(f: context(Mine) () -> Unit) {}

fun ConstraintSetScope.lambdas(any: Any, mine: Mine, base: Base, list: List<Mine>) {
    any.own { val (a, b) = createRefsFor("a") }
    mine.own { val (a, b) = createRefsFor("a") }
    build(mine) { val (a, b) = createRefsFor("a") }
    build(any) { val (a, b) = createRefsFor("a") }
    build<Any>(mine) { val (a, b) = createRefsFor("a") }
    val m: Mine = make { val (a, b) = createRefsFor("a") }
    val n = make<Mine> { val (a, b) = createRefsFor("a") }
    val o: Any = make { val (a, b) = createRefsFor("a") }
    mineDsl { val (a, b) = createRefsFor("a") }
    mineDsl2 { val (a, b) = createRefsFor("a") }
    mineDsl2 { val (a, b) = it.createRefsFor("a") }
    bounded<Mine> { val (a, b) = createRefsFor("a") }
    val f: Mine.() -> Unit = { val (a, b) = createRefsFor("a") }
    val g: ConstraintSetScope.() -> Unit = { val (a, b) = createRefsFor("a") }
    val h = fun Mine.() { val (a, b) = createRefsFor("a") }
    val i = fun ConstraintSetScope.() { val (a, b) = createRefsFor("a") }
    val j: (Mine) -> Unit = { val (a, b) = createRefsFor("a") }
    val k = if (any == 1) mine else any
    k.apply { val (a, b) = createRefsFor("a") }
    list.first().apply { val (a, b) = createRefsFor("a") }
    list.firstOrNull()?.apply { val (a, b) = createRefsFor("a") }
    list.forEach { with(it) { val (a, b) = createRefsFor("a") } }
    list.map { with(it) { val (a, b) = createRefsFor("a") } }
    val obj = object : Mine {
        override var width: Dimension = Dimension.wrapContent
        override val id: Any = 1
        fun x() { val (a, b) = createRefsFor("a") }
        val y = run { val (a, b) = createRefsFor("a"); 1 }
        val z = this@lambdas.run { val (a, b) = createRefsFor("a"); 1 }
    }
    obj.apply { val (a, b) = createRefsFor("a") }
    object {
        fun createRefsFor(s: String) = Refs(listOf(s))
        fun x() { val (a, b) = createRefsFor("a") }
    }
    val local = object {
        fun createRefsFor(s: String) = Refs(listOf(s))
    }
    with(local) { val (a, b) = createRefsFor("a") }
    if (base is Child) {
        val (a, b) = createRefsFor(base.id)
        with(base) { val (c, d) = createRefsFor(id) }
        base.run { val (c, d) = createRefsFor(id) }
    }
    val (a, b) = createRefsFor(base.id)
    if (base.id is String) {
        val (c, d) = createRefsFor(base.id)
    }
    with(base) {
        if (this is Child) {
            val (c, d) = createRefsFor(id)
        }
        if (id is String) {
            val (c, d) = createRefsFor(id)
        }
    }
    with(Child()) { val (c, d) = createRefsFor(id) }
    val createRefsFor = 1
    val (z, w) = createRefsFor("a")
    val (z1, w1) = this.createRefsFor("a")
}

fun ConstrainScope.sizes(any: Any, mine: Mine, base: Base, ref: ConstrainedLayoutReference) {
    mine.apply {
        width = Dimension.matchParent
        centerTo(ref)
        Unit
    }
    base.apply {
        height = Dimension.matchParent
        width = Dimension.matchParent
        centerTo(ref)
        Unit
    }
    any.apply {
        height = Dimension.matchParent
        width = Dimension.matchParent
        centerTo(ref)
        Unit
    }
    when (any) {
        is Mine -> {
            any.width = Dimension.matchParent
            any.run {
                width = Dimension.matchParent
                centerTo(ref)
                Unit
            }
        }
        is Base -> with(any) {
            height = Dimension.matchParent
            centerTo(ref)
            Unit
        }
    }
    centerTo(ref)
}

class Sub(val ref: ConstrainedLayoutReference) : Base() {
    var width: Dimension = Dimension.wrapContent
    fun ConstrainScope.a() {
        width = Dimension.matchParent
        height = Dimension.matchParent
        centerTo(ref)
    }
    fun b(s: ConstrainScope) = s.apply {
        width = Dimension.matchParent
        height = Dimension.matchParent
        centerTo(ref)
        Unit
    }
    fun c(s: ConstrainScope) {
        width = Dimension.matchParent
        s.centerTo(ref)
        s.start.linkTo(ref.start)
        with(s) { centerTo(ref) }
        height = Dimension.matchParent
    }
}

suspend fun ConstraintSetScope.seq() {
    sequence<Int> { val (a, b) = createRefsFor("a"); yield(1) }
    val x = buildMap<String, Any> { put("a", 1); val (a, b) = createRefsFor("a") }
    val y = lazy { val (a, b) = createRefsFor("a"); 1 }
}

context(scope: ConstraintSetScope)
fun contextual() {
    val (a, b) = scope.createRefsFor("a")
}
