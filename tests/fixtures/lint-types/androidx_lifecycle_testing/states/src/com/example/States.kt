package com.example

import androidx.lifecycle.Lifecycle
import androidx.lifecycle.Lifecycle.State
import androidx.lifecycle.Lifecycle.State.RESUMED
import androidx.lifecycle.Lifecycle.State.STARTED as BEGUN
import kotlinx.coroutines.test.runTest

enum class Mine { STARTED, STOPPED, CREATED { override fun toString() = "c" } }

object Consts {
    const val STARTED = "s"
    @JvmField val CREATED = "c"
    val RESUMED = "r"
    private val DESTROYED = "d"
    private val target = Holder()
    fun test() = runTest { target.currentState = DESTROYED }
}

class Holder {
    @JvmField var currentState: Any? = null
}

class Property {
    private val INITIALIZED = 1
    fun own(h: Holder) = runTest { h.currentState = INITIALIZED }
    fun ownThis(h: Holder) = runTest { h.currentState = this@Property.INITIALIZED }
}

fun initialized(h: Holder) = runTest { h.currentState = State.INITIALIZED }
fun destroyed(h: Holder) = runTest { h.currentState = State.DESTROYED }
fun created(h: Holder) = runTest { h.currentState = State.CREATED }
fun started(h: Holder) = runTest { h.currentState = State.STARTED }
fun resumed(h: Holder) = runTest { h.currentState = State.RESUMED }
fun full(h: Holder) = runTest { h.currentState = androidx.lifecycle.Lifecycle.State.RESUMED }
fun outer(h: Holder) = runTest { h.currentState = Lifecycle.State.RESUMED }
fun imported(h: Holder) = runTest { h.currentState = RESUMED }
fun aliased(h: Holder) = runTest { h.currentState = BEGUN }
fun event(h: Holder) = runTest { h.currentState = Lifecycle.Event.ON_START }
fun mine(h: Holder) = runTest { h.currentState = Mine.STARTED }
fun mineBody(h: Holder) = runTest { h.currentState = Mine.CREATED }
fun stopped(h: Holder) = runTest { h.currentState = Mine.STOPPED }
fun constant(h: Holder) = runTest { h.currentState = Consts.STARTED }
fun jvmField(h: Holder) = runTest { h.currentState = Consts.CREATED }
fun getter(h: Holder) = runTest { h.currentState = Consts.RESUMED }
fun parenthesized(h: Holder) = runTest { h.currentState = (State.STARTED) }
fun parenthesizedLeft(h: Holder) = runTest { (h.currentState) = State.STARTED }
fun local(h: Holder) = runTest { val STARTED = 1; h.currentState = STARTED }
fun parameter(h: Holder, STARTED: Int) = runTest { h.currentState = STARTED }
fun cast(h: Holder) = runTest { h.currentState = State.STARTED as Any }
fun asserted(h: Holder) = runTest { h.currentState = State.STARTED!! }
fun string(h: Holder) = runTest { h.currentState = "STARTED" }
fun call(h: Holder) = runTest { h.currentState = State.valueOf("STARTED") }
fun conditional(h: Holder, b: Boolean) = runTest { h.currentState = if (b) State.STARTED else State.CREATED }
fun annotated(h: Holder) = runTest { h.currentState = @Suppress("x") State.STARTED }
fun annotatedStatement(h: Holder) = runTest { @Suppress("x") h.currentState = State.STARTED }
fun safe(h: Holder?) = runTest { h?.currentState = State.STARTED }
fun assertedHolder(h: Holder?) = runTest { h!!.currentState = State.STARTED }
fun array(h: Array<Holder>) = runTest { h[0].currentState = State.STARTED }
fun made() = runTest { Holder().currentState = State.STARTED }
fun parenthesizedHolder(h: Holder) = runTest { (h).currentState = State.STARTED }
fun backticks(h: Holder) = runTest { h.`currentState` = State.`STARTED` }
fun apply(h: Holder) = runTest { h.apply { currentState = State.STARTED } }
fun with(h: Holder) = runTest { with(h) { this.currentState = State.STARTED } }
fun it(h: Holder) = runTest { h.let { it.currentState = State.STARTED } }

fun equal(h: Holder) = runTest { println(h.currentState == State.STARTED) }
fun notEqual(h: Holder) = runTest { println(h.currentState != State.STARTED) }
fun identical(h: Holder) = runTest { println(h.currentState === State.STARTED) }
fun notIdentical(h: Holder) = runTest { println(h.currentState !== State.STARTED) }
fun swapped(h: Holder) = runTest { println(State.STARTED == h.currentState) }
fun pair(h: Holder) = runTest { println(h.currentState to State.STARTED) }
fun elvis(h: Holder) = runTest { println(h.currentState ?: State.STARTED) }
fun plus(h: Holder) = runTest { println("" + h.currentState + State.STARTED) }

class Numbers {
    private var currentState = 1
    private var others = listOf<Int>()
    fun less() = runTest { println(currentState < STARTED) }
    fun add() = runTest { println(currentState + STARTED) }
    fun addThree() = runTest { println(currentState + STARTED + 1) }
    fun addAssign() = runTest { currentState += STARTED }
    fun range() = runTest { println(currentState..STARTED) }
    fun until() = runTest { println(currentState until STARTED) }
    fun rangeUntil() = runTest { println(currentState..<STARTED) }
    fun inside() = runTest { println(currentState in CREATED) }
    fun notInside() = runTest { println(currentState !in CREATED) }
    fun whenSubject() = runTest { when (currentState) { STARTED -> println() } }
    fun whenIn() = runTest { when (currentState) { in CREATED -> println() } }
    fun whenCondition() = runTest { when { currentState == STARTED -> println() } }
    fun and() = runTest { println(bool && RESUMED) }
    private val bool = true

    companion object {
        private const val STARTED = 2
        @JvmField val CREATED = listOf(1)
        private const val RESUMED = false
    }
}

class Flags {
    private val currentState = true
    fun and() = runTest { println(currentState && STARTED) }
    fun andThree(b: Boolean) = runTest { println(currentState && STARTED && b) }
    fun andThreeLast(b: Boolean) = runTest { println(b && currentState && STARTED) }
    fun or() = runTest { println(currentState || STARTED) }
    fun xor() = runTest { println(currentState xor STARTED) }

    companion object {
        private const val STARTED = true
    }
}
