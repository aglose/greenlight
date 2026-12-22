package com.example.cons

import kotlinx.coroutines.test.runTest

const val currentState = "x"
const val STARTED = "y"

fun test() = runTest { if (currentState == STARTED) println() }
