@file:JvmName("X")
package com.example

import androidx.lifecycle.Lifecycle.State
import androidx.lifecycle.Lifecycle.State.*
import com.other.*
import com.other.En.STARTED as EnStarted
import com.other.Ob.RESUMED as ObResumed
import com.other.Ob.currentState as obState
import kotlinx.coroutines.test.*
import kotlinx.coroutines.*

fun a1(h: Ren) = runTest { h.currentState = State.STARTED }
fun a2(h: Ren2) = runTest { h.currentState = State.STARTED }
fun a3() = runTest { Ren2.currentState = State.STARTED }
fun a4(h: Ren3) = runTest { h.currentState = State.STARTED }
fun a5(h: Ren4) = runTest { h.currentState = State.STARTED }
fun a6(h: Ren5) = runTest { h.currentState = State.STARTED }
fun a7(h: Ren6) = runTest { h.currentState = State.STARTED }
fun a8(h: Ren7) = runTest { h.currentState = State.STARTED }
fun a9() = runTest { Ren7.Other.currentState = State.STARTED }
fun a10() = runTest { Ren7.Other.currentState = Ren7.Other.STARTED }
fun b1(h: Ren4) = runTest { h.currentState = En.STARTED }
fun b2(h: Ren4) = runTest { h.currentState = Entry.STARTED }
fun b3(h: Ren4) = runTest { h.currentState = Entry.RESUMED }
fun b4() = runTest { println(Entry.currentState == Entry.RESUMED) }
fun b5() = runTest { println(If.currentState == If.STARTED) }
fun b6() = runTest { println(An.currentState == An.STARTED) }
fun b7(h: Da) = runTest { println(h.currentState == h.STARTED) }
fun b8(h: Ren4) = runTest { h.currentState = Ob.STARTED }
fun b9(h: Ren4) = runTest { h.currentState = Ob.RESUMED }
fun b10() = runTest { obState = State.RESUMED }
fun b11() = runTest { obState = ObResumed }
fun b12() = runTest { obState = EnStarted }
fun b13() = runTest { obState = STARTED }
fun b14() = runTest { obState = RESUMED }
fun b15(h: Rx) = runTest { h.currentState = Sx.STARTED }
fun b16(h: Rx) = runTest { h.currentState = Rx.STARTED }
fun b17(h: Gene<State>) = runTest { h.currentState = State.STARTED }
fun b18(h: GeneA) = runTest { h.currentState = State.STARTED }
fun b19(h: GeneA?) = runTest { h?.let { it.currentState = State.STARTED } }
fun b20(h: Rx) = runTest { h.currentState = h.also { it.currentState = State.STARTED }.currentState }
fun b21(h: Rx) = runTest { h.currentState = Ren.STARTED }
enum class Local { A; private var currentState: Any? = null; private val STARTED = 1; fun a() = runTest { currentState = STARTED } }
enum class Local2 { STARTED; private var currentState: Any? = null; companion object { private val STARTED = 1 }
    fun a() = runTest { currentState = STARTED }
    fun b() = runTest { currentState = Companion.STARTED }
    fun c() = runTest { currentState = Local2.STARTED } }
enum class Local3 { X { private var currentState: Any? = null; override fun a() = runTest { currentState = State.STARTED } }; abstract fun a(): Any }
class Clash { private var currentState = State.CREATED
    companion object { private var currentState = State.CREATED; var STARTED = 1 }
    fun a() = runTest { currentState = State.STARTED }
    fun b() = runTest { println(Companion.currentState == State.STARTED) }
    fun c() = runTest { println(Clash.currentState == State.STARTED) }
    fun d() = runTest { println(currentState == State.STARTED) } }
