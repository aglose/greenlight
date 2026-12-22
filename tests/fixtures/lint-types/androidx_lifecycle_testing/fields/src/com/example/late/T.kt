package com.example.late

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.runTest

lateinit var currentState: State

fun test() = runTest { currentState = State.STARTED }
