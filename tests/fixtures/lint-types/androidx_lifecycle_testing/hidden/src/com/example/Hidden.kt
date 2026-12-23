@file:JvmMultifileClass
@file:JvmName("Multi")
package com.example

import androidx.lifecycle.Lifecycle
import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*

private var currentState = State.CREATED
fun top() = runTest { currentState = State.STARTED }
class A1 { @JvmSynthetic private var currentState = State.CREATED; fun a() = runTest { currentState = State.STARTED } }
class A2 { @Transient @Deprecated("x", level = DeprecationLevel.HIDDEN) private var currentState = State.CREATED; fun a() = runTest { currentState = State.STARTED } }
class A3 { @get:Deprecated("x") private var currentState = State.CREATED; fun a() = runTest { println(currentState == State.STARTED) } }
class A4 { private var currentState: Any = 1u; private val STARTED = 1u; fun a() = runTest { currentState = STARTED } }
class A5 { private val currentState = 1u; private val STARTED = 1u; fun a() = runTest { println(currentState == STARTED) } }
class A6 { private val currentState = {}; private val STARTED = {}; fun a() = runTest { println(currentState == STARTED) } }
class A7 { private val currentState: Lifecycle.State get() = State.CREATED; private val STARTED by lazy { 1 }; fun a() = runTest { println(currentState == State.STARTED) } }
object A8 { private var currentState = State.CREATED; @JvmStatic fun a() = runTest { currentState = State.STARTED } }
class A9 private constructor(private var s: State) { constructor() : this(State.CREATED); private var currentState by ::s; fun a() = runTest { currentState = State.STARTED } }
open class B1 { private var currentState = State.CREATED; open fun a() = runTest { currentState = State.STARTED } }
class B2 : B1() { private var currentState = State.CREATED; override fun a() = runTest { currentState = State.STARTED } }
class B3 { private var currentState = State.CREATED; val o = object { private var currentState = State.CREATED; fun a() = runTest { currentState = State.STARTED }; fun b() = runTest { this@B3.currentState = State.STARTED } } }
