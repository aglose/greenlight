package com.example.del

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.runTest

private val currentState by lazy { State.CREATED }

fun test() = runTest { if (currentState == State.STARTED) println() }
