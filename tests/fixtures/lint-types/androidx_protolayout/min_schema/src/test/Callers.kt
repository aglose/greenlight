package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion

val top = twoHundred()

@RequiresSchemaVersion(major = 1, minor = 200)
val topAnnotated = twoHundred()

@field:RequiresSchemaVersion(major = 1, minor = 200)
val topField = twoHundred()

@get:RequiresSchemaVersion(major = 1, minor = 200)
val topGetter = twoHundred()

@RequiresSchemaVersion(major = 1, minor = 200)
fun twoHundred() = 3

@RequiresSchemaVersion(major = 1, minor = 300)
fun threeHundred() = 3

@RequiresSchemaVersion(major = 1, minor = 200)
fun covers200() {
    twoHundred()
    threeHundred()
}

@RequiresSchemaVersion(major = 2, minor = 0)
fun coversMajor() {
    twoHundred()
    threeHundred()
    two()
    twoTwoFifty()
}

@RequiresSchemaVersion(major = 1, minor = 500)
fun majorNotCovered() {
    two()
}

@RequiresSchemaVersion(major = MAJOR, minor = HUNDRED * 2)
fun coversByConstant() = twoHundred()

@RequiresSchemaVersion(major = 1, minor = 200)
class Annotated(val n: Int = twoHundred()) {
    val a = twoHundred()

    init {
        twoHundred()
    }

    fun f() = twoHundred()

    companion object {
        val c = twoHundred()
    }
}

class Members(
    @RequiresSchemaVersion(major = 1, minor = 200) val p: Int = twoHundred(),
) {
    @RequiresSchemaVersion(major = 1, minor = 200)
    val a = twoHundred()

    @field:RequiresSchemaVersion(major = 1, minor = 200)
    val b = twoHundred()

    @get:RequiresSchemaVersion(major = 1, minor = 200)
    val c = twoHundred()

    @get:RequiresSchemaVersion(major = 1, minor = 200)
    val d: Int get() = twoHundred()

    @RequiresSchemaVersion(major = 1, minor = 200)
    val e: Int get() = twoHundred()

    val g: Int
        @RequiresSchemaVersion(major = 1, minor = 200)
        get() = twoHundred()

    @RequiresSchemaVersion(major = 1, minor = 200)
    val h by lazy { twoHundred() }

    val i by lazy { twoHundred() }

    @RequiresSchemaVersion(major = 1, minor = 200)
    constructor(s: String) : this(twoHundred()) {
        twoHundred()
    }

    constructor(s: Long) : this(twoHundred()) {
        twoHundred()
    }

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun defaults(n: Int = twoHundred()) = n

    fun defaults2(n: Int = twoHundred()) = n

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun lambdas() {
        listOf(1).forEach { twoHundred() }
        val r = Runnable { twoHundred() }
        val o = object : Runnable {
            override fun run() {
                twoHundred()
            }

            val z = twoHundred()
        }
        fun local() = twoHundred()
        class Local {
            fun f() = twoHundred()
        }
        val f = fun() { twoHundred() }
        val x = twoHundred()
    }

    fun locals() {
        @RequiresSchemaVersion(major = 1, minor = 200)
        val x = twoHundred()

        @RequiresSchemaVersion(major = 1, minor = 200)
        fun local() = twoHundred()

        val o = object : Runnable {
            @RequiresSchemaVersion(major = 1, minor = 200)
            override fun run() {
                twoHundred()
            }
        }
    }
}

class Inherits : Feature {
    override fun one() {
        twoHundred()
    }

    override fun three() {
        twoHundred()
    }
}

val holder = object : Runnable {
    override fun run() {
        twoHundred()
    }

    val z = twoHundred()

    @RequiresSchemaVersion(major = 1, minor = 200)
    val y = twoHundred()
}

@RequiresSchemaVersion(major = 1, minor = 200)
val holderAnnotated = object : Runnable {
    override fun run() {
        twoHundred()
    }
}

@RequiresSchemaVersion(major = 1, minor = 200)
val lambdaAnnotated = { n: Int -> val q = twoHundred(); q + n }

val lambdaParameter = { n: Int -> twoHundred() }

enum class Entries(val n: Int) {
    ONE(twoHundred()),
    @RequiresSchemaVersion(major = 1, minor = 200)
    TWO(twoHundred()),
}

open class Super(n: Int)

class CallsSuper : Super(twoHundred())

class CallsSuperPrimary @RequiresSchemaVersion(major = 1, minor = 200) constructor() : Super(twoHundred())

@Suppress("ProtoLayoutMinSchema")
fun suppressed() = twoHundred()
