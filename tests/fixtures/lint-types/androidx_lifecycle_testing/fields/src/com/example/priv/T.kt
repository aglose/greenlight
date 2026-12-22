package com.example.priv

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.runTest

private var currentState = State.CREATED

fun test() = runTest { currentState = State.STARTED }
fun qualified() = runTest { com.example.priv.currentState = State.STARTED }
