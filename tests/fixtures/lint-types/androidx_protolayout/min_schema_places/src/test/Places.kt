package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200)
fun two() = 2

@RequiresSchemaVersion(major = 1, minor = 200)
fun runnable(): Runnable = Runnable {}

open class Parent(val n: Int = 0)

class PrimaryAnnotated @RequiresSchemaVersion(major = 1, minor = 200) constructor(val n: Int = two(), m: Int = two()) {
    val a = two()

    init {
        two()
    }
}

class PrimaryAnnotatedNoDefault @RequiresSchemaVersion(major = 1, minor = 200) constructor(n: Int) : Parent(two()) {
    init {
        two()
    }
}

class TwinSuper(val n: Int = 1) : Parent(two())

class Defaults(m: Int = two())

class DefaultsAndMore(m: Int = two(), n: Int)

class SecondaryOnly {
    init {
        two()
    }

    constructor(n: Int)

    constructor(s: String) {
        two()
    }
}

class PrimaryAndSecondary(n: Int) {
    init {
        two()
    }

    constructor() : this(3)
}

@JvmInline
value class Wrapped(val n: Int) {
    init {
        two()
    }

    val doubled: Int get() = two()

    fun member() = two()
}

annotation class Marker(val n: Int = 3)

object Single : Parent(two()) {
    val a = two()

    init {
        two()
    }

    fun f() = two()
}

class Delegated : Runnable by runnable()

class DelegatedTo(r: Runnable = runnable()) : Runnable by r

sealed class Sealed(val n: Int = two()) {
    init {
        two()
    }

    class A : Sealed(two())

    object B : Sealed(two())
}

abstract class Abstract(val n: Int = two()) {
    init {
        two()
    }
}

private class Private(private val n: Int = two()) {
    init {
        two()
    }
}

data class DataDefaults(val n: Int = two(), var m: Int = two())

interface Defaulted {
    val p: Int get() = two()

    fun f(n: Int = two()) = two()
}

enum class WithBody(val n: Int = two()) {
    A {
        val x = two()

        override fun f() = two()
    },
    B(two()) {
        init {
            two()
        }

        override fun f() = 1
    };

    init {
        two()
    }

    abstract fun f(): Int
}

val objectLiteral = object : Parent(two()) {
    val x = two()

    init {
        two()
    }
}

@RequiresSchemaVersion(major = 1, minor = 200)
fun annotated() {
    val o = object : Parent(two()) {
        val x = two()

        init {
            two()
        }
    }

    class Local(val n: Int = two()) : Parent(two()) {
        val x = two()

        init {
            two()
        }
    }

    fun local(n: Int = two()) = two()
}

@RequiresSchemaVersion(major = 1, minor = 200)
val objectLiteralAnnotated = object : Parent(two()) {
    val x = two()

    init {
        two()
    }
}

val lambda = {
    @RequiresSchemaVersion(major = 1, minor = 200)
    val q = two()

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun local() = two()

    val (a, b) = two() to 3
    q + a
}

@RequiresSchemaVersion(major = 1, minor = 200)
val lambdaAnnotated = {
    fun local() = two()
    val (a, b) = two() to 3
    val f = fun() = two()
    two()
}

@set:RequiresSchemaVersion(major = 1, minor = 200)
var setter: Int = two()
    get() = two()
    set(value) {
        two()
        field = two()
    }

@delegate:RequiresSchemaVersion(major = 1, minor = 200)
val delegated by lazy { two() }

class ParameterTargets(
    @param:RequiresSchemaVersion(major = 1, minor = 200) val a: Int = two(),
    @field:RequiresSchemaVersion(major = 1, minor = 200) val b: Int = two(),
    @get:RequiresSchemaVersion(major = 1, minor = 200) val c: Int = two(),
    @property:RequiresSchemaVersion(major = 1, minor = 200) val d: Int = two(),
    @RequiresSchemaVersion(major = 1, minor = 200) e: Int = two(),
)

class Bean {
    var value = 0
    var text = ""

    fun assign(thread: Thread, n: Int) {
        value = two()
        this.value = two()
        thread.priority = two()
        thread.name = "a${two()}"
        value += two()
        val list = mutableListOf(1)
        list[0] = two()
        list[two()]
        list[0] += two()
    }
}

fun expressions(n: Int, s: String?) {
    val a = if (two() > 1) two() else two()
    when (two()) {
        two() -> two()
        in 0..two() -> two()
        else -> two()
    }
    when (val x = two()) {
        1 -> x
    }
    for (i in 0..two()) two()
    while (two() > 3) two()
    do two() while (two() > 3)
    try { two() } catch (e: Exception) { two() } finally { two() }
    val b = s ?: two()
    val c = two() as Any
    val d = two() is Any
    val e = "$n ${two()} ${"x${two()}"}"
    val f = """
        ${two()}
    """.trimIndent()
    val g = -two()
    val h = !(two() == 3)
    val i = two().toString().length
    val j = (two())
    val k = two()!!
    val l = label@ two()
    val m = listOf(two(), two())
    val o = arrayOf(two())[two()]
    val p = two()..two()
    val q = Runnable { two() }
    val r = { x: Int -> two() }
    val t = fun(): Int = two()
    with(two()) { two() }
    two().let { two() }
    synchronized(this) { two() }
    require(two() == 2) { "a${two()}" }
    return Unit.also { two() }
}

fun typed(@Suppress("unused") n: Int = two(), f: () -> Int = { two() }): Int {
    return two()
}

val top: Int = two()

val topGetter: Int get() = two()

val String.extensionProperty: Int get() = two()

private val privateTop = two()

lateinit var late: String

const val CONSTANT = 3
