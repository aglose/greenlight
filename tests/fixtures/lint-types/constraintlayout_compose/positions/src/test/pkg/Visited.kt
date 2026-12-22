package test.pkg

import androidx.constraintlayout.compose.ConstraintSetScope

// Where lint looks for a call: every one here has too few arguments.
interface Base

open class Open(val any: Any?)

class Impl(val any: Any?) : Base

val scope: ConstraintSetScope = TODO()

class Delegated : Base by Impl(run { val (a, b) = scope.createRefsFor("a"); 1 })

class SuperCall : Open(run { val (a, b) = scope.createRefsFor("a"); 1 })

class SecondaryCall : Open {
    constructor() : super(run { val (a, b) = scope.createRefsFor("a"); 1 })
    constructor(i: Int) : this()
}

class ThisCall(any: Any?) {
    constructor() : this(run { val (a, b) = scope.createRefsFor("a"); 1 })
}

class DefaultInConstructor(val any: Any? = run { val (a, b) = scope.createRefsFor("a"); 1 })

enum class Entries(val any: Any?) {
    A(run { val (a, b) = scope.createRefsFor("a"); 1 }),
    B(1) {
        val inner = run { val (a, b) = scope.createRefsFor("a"); 1 }
    }
}

interface WithBody {
    val property: Any?
        get() = run { val (a, b) = scope.createRefsFor("a"); 1 }

    fun function(any: Any? = run { val (a, b) = scope.createRefsFor("a"); 1 }) {
        val (a, b) = scope.createRefsFor("a")
    }
}

object Singleton {
    val property = run { val (a, b) = scope.createRefsFor("a"); 1 }
    var other: Any?
        get() = null
        set(value) {
            val (a, b) = scope.createRefsFor("a")
        }
}

val topLevel by lazy { val (a, b) = scope.createRefsFor("a"); 1 }

val topLevelGetter: Any?
    get() {
        val (a, b) = scope.createRefsFor("a")
        return 1
    }

fun expressionBody() = run { val (a, b) = scope.createRefsFor("a"); 1 }

inline fun <reified T> inlined(block: () -> Unit) {
    val (a, b) = scope.createRefsFor("a")
}

suspend fun suspended() {
    val (a, b) = scope.createRefsFor("a")
}

fun statements(x: Any, list: MutableList<Any>, map: MutableMap<Any, Any>) {
    if (run { val (a, b) = scope.createRefsFor("a"); true }) {} else { val (a, b) = scope.createRefsFor("a") }
    while (run { val (a, b) = scope.createRefsFor("a"); true }) break
    for (i in run { val (a, b) = scope.createRefsFor("a"); 0..1 }) {}
    when (x) {
        run { val (a, b) = scope.createRefsFor("a"); 1 } -> {}
        in run { val (a, b) = scope.createRefsFor("a"); listOf(1) } -> {}
        !in run { val (a, b) = scope.createRefsFor("a"); listOf(1) } -> {}
    }
    when {
        run { val (a, b) = scope.createRefsFor("a"); true } -> {}
    }
    when (run { val (a, b) = scope.createRefsFor("a"); 1 }) {
        else -> {}
    }
    list[run { val (a, b) = scope.createRefsFor("a"); 0 }] = 1
    map[1] = run { val (a, b) = scope.createRefsFor("a"); 0 }
    list += run { val (a, b) = scope.createRefsFor("a"); 0 }
    run { val (a, b) = scope.createRefsFor("a"); list }.add(1)
    run { val (a, b) = scope.createRefsFor("a"); list }?.add(1)
    run { val (a, b) = scope.createRefsFor("a"); list }!!.add(1)
    run { val (a, b) = scope.createRefsFor("a"); 1 } as Any
    run { val (a, b) = scope.createRefsFor("a"); 1 } is Any
    -run { val (a, b) = scope.createRefsFor("a"); 1 }
    !run { val (a, b) = scope.createRefsFor("a"); true }
    run { val (a, b) = scope.createRefsFor("a"); null } ?: 1
    null ?: run { val (a, b) = scope.createRefsFor("a"); 1 }
    1 + run { val (a, b) = scope.createRefsFor("a"); 1 }
    1 to run { val (a, b) = scope.createRefsFor("a"); 1 }
    run { val (a, b) = scope.createRefsFor("a"); 1 }..2
    run { val (a, b) = scope.createRefsFor("a"); 1 }::class
    run { val (a, b) = scope.createRefsFor("a"); "" }::length
    listOf(*run { val (a, b) = scope.createRefsFor("a"); arrayOf(1) })
    val anonymous = object : Open(run { val (a, b) = scope.createRefsFor("a"); 1 }) {
        val inner = run { val (a, b) = scope.createRefsFor("a"); 1 }
        init {
            val (a, b) = scope.createRefsFor("a")
        }
        fun member() {
            val (a, b) = scope.createRefsFor("a")
        }
    }
    val delegated = object : Base by Impl(run { val (a, b) = scope.createRefsFor("a"); 1 }) {}
    class Local {
        val inner = run { val (a, b) = scope.createRefsFor("a"); 1 }
        fun member() {
            val (a, b) = scope.createRefsFor("a")
        }
    }
    val local by lazy { val (a, b) = scope.createRefsFor("a"); 1 }
    val function = fun() = run { val (a, b) = scope.createRefsFor("a"); 1 }
    fun named() = run { val (a, b) = scope.createRefsFor("a"); 1 }
    {
        val (a, b) = scope.createRefsFor("a")
    }
    try {
    } catch (e: Exception) {
        val (a, b) = scope.createRefsFor("a")
    }
    list.forEach list@{ val (a, b) = scope.createRefsFor("a"); return@list }
    if (x == 1) throw run { val (a, b) = scope.createRefsFor("a"); Exception() }
    val (outer, second) = run { val (a, b) = scope.createRefsFor("a"); listOf(1, 2) }
    var y = 0
    y = run { val (a, b) = scope.createRefsFor("a"); 1 }
    list.let { (first) -> val (a, b) = scope.createRefsFor("a") }
    (run { val (a, b) = scope.createRefsFor("a"); 1 })
    return run { val (a, b) = scope.createRefsFor("a") }
}

fun deep(list: List<() -> (() -> Unit)>) {
    run { val (a, b) = scope.createRefsFor("a"); { } }()
    run { val (a, b) = scope.createRefsFor("a"); { } }.invoke()
    list[run { val (a, b) = scope.createRefsFor("a"); 0 }]()
    list[run { val (a, b) = scope.createRefsFor("a"); 0 }].invoke()()
    (run { val (a, b) = scope.createRefsFor("a"); { } })()
    val f = { val (a, b) = scope.createRefsFor("a") }
    { val (a, b) = scope.createRefsFor("a") }()
    fun() { val (a, b) = scope.createRefsFor("a") }()
    listOf(1).run { val (a, b) = scope.createRefsFor("a"); { } }()
}
