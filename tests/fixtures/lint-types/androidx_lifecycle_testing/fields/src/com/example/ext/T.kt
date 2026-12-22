package com.example.ext

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.runTest

private var String.currentState: State
    get() = State.CREATED
    set(value) { println(value) }

fun test() = runTest { "x".currentState = State.STARTED }
