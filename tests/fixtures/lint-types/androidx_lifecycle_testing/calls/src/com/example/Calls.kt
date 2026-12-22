package com.example

import androidx.lifecycle.Lifecycle.State
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.runTest as aliased

class Calls {
    private var currentState = State.CREATED
    private val scope = TestScope()

    fun plain() = runTest { currentState = State.STARTED }
    fun context() = runTest(UnconfinedTestDispatcher()) { currentState = State.STARTED }
    fun timeout() = runTest(timeout = 5.seconds) { currentState = State.STARTED }
    fun both() = runTest(UnconfinedTestDispatcher(), 5.seconds) { currentState = State.STARTED }
    @Suppress("DEPRECATION") fun millis() = runTest(UnconfinedTestDispatcher(), 5000L) { currentState = State.STARTED }
    fun millisNamed() = runTest(dispatchTimeoutMs = 5000L) { currentState = State.STARTED }
    fun named() = runTest(testBody = { currentState = State.STARTED })
    fun namedFirst() = runTest(testBody = { currentState = State.STARTED }, timeout = 5.seconds)
    fun positional() = runTest(UnconfinedTestDispatcher(), 5.seconds, { currentState = State.STARTED })
    fun onScope() = scope.runTest { currentState = State.STARTED }
    fun onScopeTimeout() = scope.runTest(5.seconds) { currentState = State.STARTED }
    fun onNewScope() = TestScope().runTest { currentState = State.STARTED }
    fun onNewScopeNextLine() = TestScope()
        .runTest { currentState = State.STARTED }
    fun safe(s: TestScope?) = s?.runTest { currentState = State.STARTED }
    fun inScope() = with(scope) { runTest { currentState = State.STARTED } }
    fun byAlias() = aliased { currentState = State.STARTED }
    fun byName() = kotlinx.coroutines.test.runTest { currentState = State.STARTED }
    fun backticks() = `runTest` { currentState = State.STARTED }
    fun anonymous() = runTest(testBody = fun TestScope.() { currentState = State.STARTED })
    fun labeled() = runTest body@{ currentState = State.STARTED }
    fun annotated() = runTest(testBody = @Suppress("x") { currentState = State.STARTED })
    fun annotatedTrailing() = runTest @Suppress("x") { currentState = State.STARTED }
    fun parenthesized() = runTest(testBody = ({ currentState = State.STARTED }))
    fun conditional(b: Boolean) = runTest(testBody = if (b) ({ currentState = State.STARTED }) else ({ }))
    fun inContext() = runTest(scope.also { currentState = State.STARTED }.coroutineContext) { }
    fun reference() = runTest(testBody = ::body)
    private suspend fun body(s: TestScope) { currentState = State.STARTED }
    fun variable() {
        val b: suspend TestScope.() -> Unit = { currentState = State.STARTED }
        runTest(testBody = b)
    }
    fun launched() = runTest { launch { currentState = State.STARTED } }
    fun blocking() = runBlocking { currentState = State.STARTED }
    fun outside() { currentState = State.STARTED }
    fun wrongArguments() = runTest("x") { currentState = State.STARTED }
    @Suppress("TestLifecycleOwnerInCoroutine") fun suppressed() = runTest { currentState = State.STARTED }
}

class Mine {
    private var currentState = State.CREATED
    private fun runTest(testBody: () -> Unit) = testBody()
    fun own() = runTest { currentState = State.STARTED }
}
