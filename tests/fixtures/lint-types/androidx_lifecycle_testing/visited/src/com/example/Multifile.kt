@file:JvmMultifileClass
@file:JvmName("Mm")
package com.example
import kotlinx.coroutines.test.*
import androidx.lifecycle.Lifecycle.State
val mx = runTest { h.currentState = State.STARTED }
val my by lazy { runTest { h.currentState = State.STARTED } }
val mz get() = runTest { h.currentState = State.STARTED }
fun mw() = runTest { h.currentState = State.STARTED }
class Mq { val x = runTest { h.currentState = State.STARTED } }
