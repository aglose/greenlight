package com.example.impo

import androidx.lifecycle.Lifecycle.State
import com.example.jvm.currentState as aliased
import com.example.jvm.currentState
import kotlinx.coroutines.test.runTest

fun test() = runTest { currentState = State.STARTED }
fun alias() = runTest { aliased = State.STARTED }
