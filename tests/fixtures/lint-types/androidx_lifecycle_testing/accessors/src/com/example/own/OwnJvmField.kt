package com.example.own

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.runTest

annotation class JvmField

typealias Exposed = kotlin.jvm.JvmField

class Named {
    @JvmField var currentState = State.CREATED
    fun assign() = runTest { currentState = State.STARTED }
}

class Aliased {
    @Exposed var currentState = State.CREATED
    fun assign() = runTest { currentState = State.STARTED }
}
