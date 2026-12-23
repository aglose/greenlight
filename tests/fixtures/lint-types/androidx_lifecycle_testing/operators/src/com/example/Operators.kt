package com.example

import androidx.lifecycle.*
import androidx.lifecycle.Lifecycle.State
import androidx.lifecycle.testing.TestLifecycleOwner
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.test.*

class Operators { private var currentState: State? = null
    fun a() = runTest { currentState = State.STARTED; launch { currentState = null } }
    fun b() = runTest { currentState = State.STARTED; delay(1); advanceUntilIdle(); println(currentState) }
    fun c() = runTest { withContext(Dispatchers.IO) { currentState = State.STARTED } }
    fun d() = runTest { val currentState = State.CREATED; println(currentState == State.STARTED) }
    fun e() = runTest { var currentState = State.CREATED; run { currentState = State.STARTED } }
    fun f() = runTest { fun g(currentState: State) = currentState == State.STARTED; g(State.CREATED) }
    fun g() = runTest { listOf(State.CREATED).forEach { currentState -> println(currentState == State.STARTED) } }
    fun h() = runTest { listOf(State.CREATED).any { it == State.STARTED } }
    fun i() = runTest { val o = object { val currentState = State.CREATED }; println(o.currentState == State.STARTED) }
    fun j() = runTest { data class D(val currentState: State); println(D(State.CREATED).currentState == State.STARTED) }
    fun k() = runTest { for ((currentState, b) in listOf(State.CREATED to 1)) println(currentState == State.STARTED) }
    fun l() = runTest { try { } catch (currentState: Exception) { println(currentState == State.STARTED) } }
    fun m() = runTest { currentState = State.STARTED; when (currentState) { State.STARTED -> {} ; else -> {} } }
    fun n() = runTest { currentState = State.STARTED; other = 1 }
    fun o() = runTest { currentState = State.STARTED; other += 1 }
    fun p() = runTest { currentState = State.STARTED; other++ }
    fun q() = runTest { currentState = State.STARTED; other = K }
    fun r() = runTest { currentState = State.STARTED; other = Int.MAX_VALUE }
    fun s() = runTest { currentState = State.STARTED; println(other + K) }
    fun t() = runTest { currentState = State.STARTED; println("$other" + K) }
    fun u() = runTest { currentState = State.STARTED; println(other in K..other) }
    fun v() = runTest { currentState = State.STARTED; println(other in 1..2) }
    fun w() = runTest { currentState = State.STARTED; when (other) { K -> {}; in K..other -> {}; else -> {} } }
    fun x() = runTest { currentState = State.STARTED; when { other == K -> {}; else -> {} } }
    fun y() = runTest { currentState = State.STARTED; for (i in other..K) {} }
    fun z() = runTest { currentState = State.STARTED; for (i in other until K) {} }
    fun aa() = runTest { currentState = State.STARTED; for (i in other downTo K step K) {} }
    fun ab() = runTest { currentState = State.STARTED; println(arr[other - K]) }
    fun ac() = runTest { currentState = State.STARTED; val (a, b) = other to K }
    fun ad() = runTest { currentState = State.STARTED; other = K.also { } }
    fun ae() = runTest { currentState = State.STARTED; println(other == K || other == 1) }
    fun af() = runTest { currentState = State.STARTED; println(flag && flag2) }
    fun ag() = runTest { currentState = State.STARTED; println(flag && flag2 && flag) }
    fun ah() = runTest { currentState = State.STARTED; println(other ?: K) }
    fun ai() = runTest { currentState = State.STARTED; println(other == K == flag) }
    fun aj() = runTest { currentState = State.STARTED; println(other + K + other) }
    fun ak() = runTest { currentState = State.STARTED; println(other + 1 + K + other) }
    fun al() = runTest { currentState = State.STARTED; println(1 + (other + K)) }
    fun am() = runTest { currentState = State.STARTED; println(other + K * other) }
    fun an() = runTest { currentState = State.STARTED; println(1 + other * K) }
    fun ao() = runTest { currentState = State.STARTED; println(flag || other == K || flag2) }
    fun ap() = runTest { currentState = State.STARTED; println(1 + 2 + other * K) }
    fun aq() = runTest { println(flag && currentState == State.STARTED && flag2) }
    fun ar() = runTest { println(flag && currentState == State.STARTED) }
    fun at() = runTest { println(flag && flag2 && currentState == State.STARTED) }
    fun au() = runTest { println(flag && currentState == State.STARTED || flag2) }
    fun av() = runTest { println(flag && flag2 || currentState == State.STARTED) }
    fun aw() = runTest { println((flag && flag2) == (currentState == State.STARTED)) }
    fun ax() = runTest { println((currentState == State.STARTED) == (flag && flag2)) }
    fun ay() = runTest { println(currentState == State.STARTED || flag && flag2) }
    fun az() = runTest { println(currentState == State.STARTED && flag && flag2) }
    private var other = 0
    private val flag = true
    private val flag2 = true
    private val arr = arrayOf(1)
    companion object { private const val K = 2 }
}
