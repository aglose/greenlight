package com.example

import androidx.lifecycle.Lifecycle
import androidx.lifecycle.testing.TestLifecycleOwner
import kotlinx.coroutines.test.runTest

fun setsInRunTest() = runTest {
    val owner = TestLifecycleOwner()
    owner.currentState = Lifecycle.State.RESUMED
}

fun suspending() = runTest {
    val owner = TestLifecycleOwner()
    owner.setCurrentState(Lifecycle.State.RESUMED)
}

fun reads() = runTest {
    val owner = TestLifecycleOwner()
    if (owner.currentState == Lifecycle.State.RESUMED) println("x")
}

fun readsField() = runTest {
    val owner = Fielded()
    if (owner.currentState == Lifecycle.State.RESUMED) println("x")
}

class Fielded {
    @JvmField var currentState: Lifecycle.State = Lifecycle.State.CREATED
}

class Plain {
    var currentState: Lifecycle.State = Lifecycle.State.CREATED
}

class Private {
    private var currentState: Lifecycle.State = Lifecycle.State.CREATED

    fun test() = runTest {
        currentState = Lifecycle.State.STARTED
    }

    fun testThis() = runTest {
        this@Private.currentState = Lifecycle.State.STARTED
    }

    fun testCompare() = runTest {
        if (currentState == Lifecycle.State.STARTED) println("x")
    }
}

fun setsPlain(p: Plain) = runTest {
    p.currentState = Lifecycle.State.STARTED
}

fun setsFielded(p: Fielded) = runTest {
    p.currentState = Lifecycle.State.STARTED
}

fun setsLocal() = runTest {
    var currentState = Lifecycle.State.STARTED
    currentState = Lifecycle.State.RESUMED
    println(currentState)
}

var currentState: Lifecycle.State = Lifecycle.State.STARTED

fun setsTop() = runTest {
    currentState = Lifecycle.State.RESUMED
}
