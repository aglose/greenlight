package kotlinx.coroutines.test

import androidx.lifecycle.Lifecycle.State

class Runner {
    private var currentState = State.CREATED
    fun runTest(a: Int, testBody: () -> Unit) = testBody()
    fun runTest(a: String, b: String, body: () -> Unit) = body()
    fun runTest(testBody: State, a: Boolean) = println(testBody)
    fun runTest(testBody: Boolean, a: List<Int>) = println(testBody)
    fun body() = runTest(1) { currentState = State.STARTED }
    fun otherName() = runTest("a", "b") { currentState = State.STARTED }
    fun noLambda() = runTest(currentState == State.STARTED, listOf(1))
    fun swapped() = runTest(a = listOf(1), testBody = currentState == State.STARTED)
}

class Vararg {
    private var currentState = State.CREATED
    fun runTest(vararg testBody: () -> Unit) = testBody.forEach { it() }
    fun first() = runTest({ currentState = State.STARTED }, { })
    fun second() = runTest({ }, { currentState = State.STARTED })
}

class Constructed {
    private var currentState = State.CREATED
    inner class runTest(testBody: () -> Unit)
    fun made() = runTest { currentState = State.STARTED }
}

class Renamed {
    private var currentState = State.CREATED
    @JvmName("other") fun runTest(testBody: () -> Unit) = testBody()
    internal fun runTest(testBody: () -> Unit, a: Int) = testBody()
    @JvmName("runTest") fun renamed(testBody: () -> Unit, a: Int, b: Int) = testBody()
    fun made() = runTest { currentState = State.STARTED }
    fun mangled() = runTest({ currentState = State.STARTED }, 1)
    fun toRunTest() = renamed({ currentState = State.STARTED }, 1, 1)
}

class Local {
    private var currentState = State.CREATED
    fun local() {
        fun runTest(testBody: () -> Unit) = testBody()
        runTest { currentState = State.STARTED }
    }
    fun value(runTest: (() -> Unit) -> Unit) = runTest { currentState = State.STARTED }
}

fun String.runTest(testBody: () -> Unit) = testBody()

class Extension {
    private var currentState = State.CREATED
    fun extension() = "x".runTest { currentState = State.STARTED }
    fun infixed() = "x" runTest { currentState = State.STARTED }
}
