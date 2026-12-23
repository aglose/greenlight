package com.example.pub

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.runTest

var currentState = State.CREATED

fun test() = runTest { currentState = State.STARTED }
