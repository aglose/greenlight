package com.example.jvm

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.runTest

@JvmField var currentState = State.CREATED

fun test() = runTest { currentState = State.STARTED }
