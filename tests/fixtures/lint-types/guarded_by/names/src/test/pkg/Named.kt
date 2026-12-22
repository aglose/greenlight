@file:JvmName("Renamed")

package test.pkg

import androidx.annotation.GuardedBy
import kotlin.concurrent.withLock
import java.util.concurrent.locks.ReentrantLock

private val named = Any()
@GuardedBy("named") private var e = 0
@GuardedBy("Renamed.class") private var g = 0
@GuardedBy("NamedKt.class") private var h = 0
@Synchronized fun useNamed() { e++; g++; d(); println(c) }
var topAccessor: Int
    @Synchronized get() = e + g
    set(value) { e = value; synchronized(named) { e = value } }

annotation class Own
annotation class Marker(val value: String)

class NamedCompanion {
    @GuardedBy("Factory") private var a = 0
    @GuardedBy("Factory.class") private var b = 0
    @GuardedBy("factoryLock") private var c = 0

    fun f() {
        a++; b++; c++
        synchronized(Factory) { a++; b++ }
        synchronized(NamedCompanion) { a++ }
        synchronized(NamedCompanion.Factory) { a++ }
        synchronized(Factory::class.java) { b++ }
        synchronized(factoryLock) { c++ }
        Factory.g()
        g()
        x++
    }

    companion object Factory {
        private val factoryLock = Any()
        @GuardedBy("this") private var x = 0
        @GuardedBy("Factory.this") private var y = 0
        @GuardedBy("Factory.class") private var z = 0
        @GuardedBy("factoryLock") var w = 0
        @GuardedBy("this") fun g() {}
        @GuardedBy("factoryLock") @JvmStatic fun h() {}
        @GuardedBy("this") @JvmStatic fun i() {}

        @Synchronized fun s() { g(); z++; x++ }
        @JvmStatic @Synchronized fun t() { g(); z++; h(); i() }
        fun u() { h(); i(); synchronized(this) { g(); i() }; synchronized(factoryLock) { h(); w++ } }

        object Deep {
            @GuardedBy("factoryLock") private var q = 0
            @GuardedBy("this") private var r = 0
            fun v() { q++; r++; synchronized(factoryLock) { q++ }; synchronized(this) { r++ }; synchronized(Deep) { r++ } }
        }
    }
}

class `Odd Class` {
    private val `the lock` = Any()
    @GuardedBy("the lock") private var `the value` = 0
    @GuardedBy("this") private var `in` = 0

    fun `a function`() {
        `the value`++
        this.`the value`++
        `in`++
        synchronized(`the lock`) { `the value`++ }
        synchronized(this@`Odd Class`) { `in`++ }
    }
}

fun interface Action { fun act(): Int }

data object Single {
    @GuardedBy("this") private var n = 0
    @GuardedBy("INSTANCE") private var m = 0
    @GuardedBy("Single.INSTANCE") private var o = 0
    fun f() { n++; m++; o++; synchronized(Single) { n++; m++; o++ }; synchronized(this) { n++; m++ } }
    val action = Action { n }
    fun make() = Action { n }
    @Synchronized fun makeHeld() = Action { n }
}

interface WithCompanion {
    companion object {
        private val lock = Any()
        @GuardedBy("lock") private var n = 0
        @GuardedBy("this") private var t = 0
        fun f() { n++; t++; synchronized(lock) { n++ }; synchronized(this) { t++ } }
    }
    @get:GuardedBy("this") var abstractProperty: Int
    @GuardedBy("this") fun byDefault() { abstractProperty++ }
    fun callsDefault() { byDefault(); abstractProperty = 1; println(abstractProperty) }
    @Synchronized fun synchronizedDefault() { byDefault() }
}

class Parameters(@GuardedBy("x") plain: Int, private val lock: ReentrantLock, @field:GuardedBy("lock") private var field: Int) {
    init { field = plain; lock.withLock { field = 1 } }
    constructor(n: Int) : this(n, ReentrantLock(), n) { field++ }
    fun f(@GuardedBy("lock") p: Int) { field = p; println(field) }
    fun locals() {
        class Local(@GuardedBy("lock") val x: Int, val y: Int = x) {
            val z = x
            init { println(x) }
            fun f() = x
        }
        field++
        Local(1).x
        Local(1).f()
    }
    fun shadowed(field: Int) { println(field); println(this.field) }
    fun shadowedLocal() { val field = field; println(field) }
    fun shadowedLambda() { listOf(1).forEach { field -> println(field) } }
    fun shadowedLock(lock: ReentrantLock) { lock.withLock { field++ } }
    fun named() { NamedArgs(field = 1).copy(field = field) }
    fun label() { field@ for (i in 0..1) { break@field } }
}

data class NamedArgs(val field: Int)

class Generic<T> where T : Any {
    @GuardedBy("this") private var t: T? = null
    @GuardedBy("this") private var f: ((T) -> Unit)? = null
    @GuardedBy("this") private var g: (Int) -> Int = { it }

    fun use(o: Generic<out T>, p: Generic<*>) {
        t = o.t
        p.t.toString()
        f?.invoke(t!!)
        g(1)
        g.invoke(1)
        f = { t = it }
        g = ::plus
    }

    private fun plus(n: Int) = n
}

class References {
    private val lock = Any()
    @GuardedBy("lock") private fun f() {}
    @GuardedBy("lock") private fun over(x: Int) = x
    @GuardedBy("lock") private fun over(x: String) = x
    private fun half(x: Int) = x
    @GuardedBy("lock") private fun half(x: String) = x
    @get:GuardedBy("lock") val p get() = 1
    @GuardedBy("lock") private val q = 1
    @GuardedBy("lock") val r = 1

    fun use(o: References) {
        val a = ::f
        val b = this::f
        val c = o::f
        val d = References::f
        listOf(1).map(::over)
        listOf(1).map(this::over)
        listOf(1).map(::half)
        listOf(::p, ::q, ::r, o::p, References::p)
        synchronized(lock) { run(::f); val x = ::f }
        java.util.Optional.of(1).map(::over)
        println("$a $b $c $d")
    }

    val inField = ::f
    init { run(::f) }
}

fun References.outside() = listOf(this::p, References::p, ::p)

class Nesting {
    object Inside {
        val lock = Any()
        @GuardedBy("INSTANCE") private var a = 0
        @GuardedBy("Inside.INSTANCE") private var b = 0
        @GuardedBy("lock") var c = 0
        fun f() { a++; b++; synchronized(Inside) { a++ } }
    }

    companion object {
        @GuardedBy("Companion") private var d = 0
        @GuardedBy("Nesting.Companion") private var e = 0
        fun f() { d++; e++; synchronized(Companion) { d++ }; synchronized(this) { d++ } }
    }

    enum class Kind { ONE, TWO }

    @GuardedBy("Kind.ONE") private var g = 0
    @GuardedBy("Inside") private var h = 0
    @GuardedBy("Inside.lock") private var i = 0

    fun f() {
        g++; h++; i++; Inside.c++
        synchronized(Inside.lock) { i++; Inside.c++ }
        synchronized(Nesting.Inside.lock) { i++; Inside.c++ }
        with(Inside) { c++; synchronized(lock) { c++ } }
        Inside.apply { synchronized(lock) { c++ } }
    }
}

object Outermost {
    private val lock = Any()
    @GuardedBy("lock") private var x = 0
    object Within { fun f() { x++; synchronized(lock) { x++ }; synchronized(Outermost.lock) { Outermost.x++ } } }
    class Plain { fun f() { x++; Outermost.x++; synchronized(lock) { x++ } } }
    val anonymous = object : Runnable { override fun run() { x++; synchronized(lock) { x++ } } }
    private fun String.ext() { x++; synchronized(lock) { x++ } }
}

object Operators {
    @get:GuardedBy("this") @set:GuardedBy("this") var guardedValue = 0
    @GuardedBy("this") operator fun invoke(n: Int) = n
    fun f(o: Operators) { Operators(1); o(1); o.invoke(1); synchronized(this) { invoke(1) }; "a"(1) }
    private operator fun String.invoke(n: Int) = n
}
