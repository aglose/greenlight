package com.example

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.runTest

class Order {
    private var currentState = State.CREATED
    private var other = State.CREATED
    private var others = arrayOf(State.CREATED)

    fun lastSets() = runTest {
        other = State.STARTED
        currentState = State.STARTED
    }

    fun lastDoesNot() = runTest {
        currentState = State.STARTED
        other = State.STARTED
    }

    fun lastIsEvent() = runTest {
        currentState = State.STARTED
        currentState = other
    }

    fun lastIsNoField() = runTest {
        currentState = State.STARTED
        println(1 + 2)
        val x = 1 == 2
        others[0] = State.STARTED
        currentState = State.valueOf("STARTED")
    }

    fun lastComparesLocal() = runTest {
        val local = State.STARTED
        currentState = State.STARTED
        println(local == State.STARTED)
    }

    fun nestedAfter() = runTest {
        currentState = State.STARTED
        if (true) {
            listOf(1).forEach { println(other == State.STARTED) }
        }
    }

    fun nestedBefore() = runTest {
        listOf(1).forEach { println(other == State.STARTED) }
        if (true) {
            currentState = State.STARTED
        }
    }

    fun insideReceiver() = runTest {
        this@Order.also { println(other == State.STARTED) }.currentState = State.STARTED
    }

    fun insideReceiverSets() = runTest {
        this@Order.also { it.currentState = State.STARTED }.other = State.STARTED
    }

    fun conditionSets() = runTest {
        if (currentState == State.STARTED) {
            println("x")
        }
    }

    fun branches() = runTest {
        if (true) currentState = State.STARTED else other = State.STARTED
    }

    fun branchesSwapped() = runTest {
        if (true) other = State.STARTED else currentState = State.STARTED
    }

    fun doWhile() = runTest {
        do {
            currentState = State.STARTED
        } while (other == State.STARTED)
    }

    fun doWhileSwapped() = runTest {
        do {
            other = State.STARTED
        } while (currentState == State.STARTED)
    }

    fun whileLoop() = runTest {
        while (other == State.STARTED) {
            currentState = State.STARTED
        }
    }

    fun forLoop() = runTest {
        for (i in listOf(other == State.STARTED)) currentState = State.STARTED
    }

    fun tryFinally() = runTest {
        try {
            currentState = State.STARTED
        } finally {
            other = State.STARTED
        }
    }

    fun twoInOne() = runTest {
        println(listOf(currentState == State.STARTED, other == State.STARTED))
    }

    fun twoInOneSwapped() = runTest {
        println(listOf(other == State.STARTED, currentState == State.STARTED))
    }

    fun inEquality() = runTest {
        println((other == State.STARTED) == (currentState == State.STARTED))
    }

    fun inEqualitySwapped() = runTest {
        println((currentState == State.STARTED) == (other == State.STARTED))
    }

    fun localClassAfter() = runTest {
        currentState = State.STARTED
        class C { fun f() { other = State.STARTED } }
        C().f()
    }

    fun twoRuns() {
        runTest { currentState = State.STARTED }
        runTest { other = State.STARTED }
    }

    fun nestedRuns() = runTest {
        runTest { currentState = State.STARTED }
    }

    fun insideIndexOf() = runTest {
        holders[if (other == State.STARTED) 0 else 1].currentState = State.STARTED
    }

    private val holders = arrayOf(this)

    fun whenBranches(a: Int) = runTest {
        when (a) {
            1 -> currentState = State.STARTED
            2 -> other = State.STARTED
        }
    }

    fun whenSubject() = runTest {
        when (other == State.STARTED) {
            true -> currentState = State.STARTED
            else -> {}
        }
    }

    fun objectMembers() = runTest {
        val o = object {
            fun a() { currentState = State.STARTED }
            fun b() { other = State.STARTED }
        }
        println(o)
    }

    fun elvisOperands(a: Boolean?) = runTest {
        println(a?.and(currentState == State.STARTED) ?: (other == State.STARTED))
    }

    fun chained() = runTest {
        listOf(1).filter { currentState == State.STARTED }.map { other == State.STARTED }
    }

    fun chainedSwapped() = runTest {
        listOf(1).filter { other == State.STARTED }.map { currentState == State.STARTED }
    }

    fun template() = runTest {
        println("${currentState == State.STARTED} ${other == State.STARTED}")
    }

    fun localFunction() = runTest {
        currentState = State.STARTED
        fun f() { other = State.STARTED }
        f()
    }

    fun doWhileBefore() = runTest {
        other = State.STARTED
        do { currentState = State.STARTED } while (true)
    }

    fun unresolvedAfter() = runTest {
        currentState = State.STARTED
        nowhere.thing = State.STARTED
    }
}
