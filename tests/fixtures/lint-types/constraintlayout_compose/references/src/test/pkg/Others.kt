package test.pkg.others

import androidx.constraintlayout.compose.ConstraintSet
import androidx.constraintlayout.compose.ConstraintSetScope
import androidx.constraintlayout.compose.MotionSceneScope

// Functions of this name that are not the library's.
class Refs(val ids: List<Any>) {
    operator fun component1() = ids[0]
    operator fun component2() = ids[1]
}

class Mine {
    fun createRefsFor(vararg ids: Any) = Refs(ids.toList())
}

fun createRefsFor(vararg ids: Any) = Refs(ids.toList())

fun ConstraintSetScope.createRefsFor(first: Int, second: Int, third: Int, fourth: () -> Unit) = Refs(listOf(first))

fun Mine.uses() {
    val (a, b) = createRefsFor("a")
}

fun topLevel(scope: ConstraintSetScope) {
    val (a, b) = createRefsFor("a")
    val (c, d) = scope.createRefsFor("a")
    val (e, f) = scope.createRefsFor(1, 2, 3) {}
    with(scope) {
        val (g, h) = createRefsFor("a")
        with(Mine()) {
            val (i, j) = createRefsFor("a")
        }
    }
    with(Mine()) {
        with(scope) {
            val (i, j) = createRefsFor("a")
        }
    }
}

fun local(scope: ConstraintSetScope) {
    scope.apply {
        fun createRefsFor(vararg ids: Any) = Refs(ids.toList())
        val (a, b) = createRefsFor("a")
        val (c, d) = this.createRefsFor("a")
    }
}

class Wrapper(scope: ConstraintSetScope) {
    val refs = scope.run {
        val (a, b) = createRefsFor("a")
        a
    }

    init {
        val (c, d) = scope.createRefsFor("a")
    }

    constructor(scope: ConstraintSetScope, other: Int) : this(scope) {
        val (e, f) = scope.createRefsFor("a")
    }

    constructor(scope: ConstraintSetScope, other: String) : this(scope)

    companion object {
        val set = ConstraintSet {
            val (g, h) = createRefsFor("a")
        }
    }

    val getter: Any
        get() {
            val (i, j) = MotionSceneScope().createRefsFor("a")
            return i
        }

    val lazily by lazy {
        val (k, l) = MotionSceneScope().createRefsFor("a")
        k
    }
}

fun unresolved(scope: ConstraintSetScope) {
    val (a, b) = scope.createRefsFor(missing)
    val (c, d) = nothing.createRefsFor("a")
    val (e, f) = scope.createRefsFor("a", missing())
}

@Suppress("IncorrectReferencesDeclaration")
fun suppressed(scope: ConstraintSetScope) {
    val (a, b) = scope.createRefsFor("a")
}

fun suppressedStatement(scope: ConstraintSetScope) {
    @Suppress("IncorrectReferencesDeclaration")
    val (a, b) = scope.createRefsFor("a")
    //noinspection IncorrectReferencesDeclaration
    val (c, d) = scope.createRefsFor("a")
}

fun places(scope: ConstraintSetScope, x: Any) {
    when (x) {
        is String if (run { val (a, b) = scope.createRefsFor("a"); true }) -> {}
        else -> { val (a, b) = scope.createRefsFor("a") }
    }
    when (val y = run { val (a, b) = scope.createRefsFor("a"); 1 }) {
        1 -> {}
    }
    run { val (a, b) = scope.createRefsFor("a"); { 1 } }()
    ({ val (a, b) = scope.createRefsFor("a"); { 1 } })()
    val text = "${run { val (a, b) = scope.createRefsFor("a"); 1 }}"
    do { val (a, b) = scope.createRefsFor("a") } while (run { val (a, b) = scope.createRefsFor("a"); true })
    try { val (a, b) = scope.createRefsFor("a") } finally { val (a, b) = scope.createRefsFor("a") }
    val fn = fun() { val (a, b) = scope.createRefsFor("a") }
    fun inner(q: Any = run { val (a, b) = scope.createRefsFor("a"); 1 }) { val (a, b) = scope.createRefsFor("a") }
    val list = listOf(1)
    list[run { val (a, b) = scope.createRefsFor("a"); 0 }]
    label@ run { val (a, b) = scope.createRefsFor("a") }
    @Suppress("X") run { val (a, b) = scope.createRefsFor("a") }
}
