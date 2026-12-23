package com.example

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.runTest

annotation class Marked(val value: Boolean)

open class Taker(val b: Boolean) { constructor() : this(true) }

fun function(b: Boolean): () -> Unit = { println(b) }

class Shapes {
    private var currentState = State.CREATED

    fun template() = runTest { println("${currentState == State.STARTED}") }
    fun templateLong() = runTest { println("""a ${currentState == State.STARTED} b""") }
    fun argument() = runTest { println(currentState == State.STARTED) }
    fun namedArgument() = runTest { println(message = currentState == State.STARTED) }
    fun index() = runTest { println(mapOf(true to 1)[currentState == State.STARTED]) }
    fun negated() = runTest { println(!(currentState == State.STARTED)) }
    fun returned() = runTest { return@runTest run { currentState = State.STARTED } }
    fun thrown() = runTest { throw IllegalStateException("${currentState == State.STARTED}") }
    fun initializer() = runTest { val x = currentState == State.STARTED }
    fun delegate() = runTest { val x by lazy { currentState == State.STARTED } }
    fun destructured() = runTest { val (a, b) = Pair(currentState == State.STARTED, 1) }
    fun localFunction() = runTest { fun f() { currentState = State.STARTED } }
    fun localFunctionExpression() = runTest { fun f() = currentState == State.STARTED }
    fun localFunctionDefault() = runTest { fun f(b: Boolean = currentState == State.STARTED) {} }
    fun anonymousFunction() = runTest { val f = fun() { currentState = State.STARTED } }
    fun localClass() = runTest { class C { fun f() { currentState = State.STARTED } } }
    fun localClassInit() = runTest { class C { init { currentState = State.STARTED } } }
    fun localClassProperty() = runTest { class C { val x = currentState == State.STARTED } }
    fun localClassPublicProperty() = runTest { class C { val x: Boolean get() = currentState == State.STARTED } }
    fun localClassSuper() = runTest { class C : Taker(currentState == State.STARTED) }
    fun localClassDefault() = runTest { class C(b: Boolean = currentState == State.STARTED) }
    fun localClassSecondary() = runTest { class C { constructor() { currentState = State.STARTED } } }
    fun localClassSecondaryCall() = runTest { class C : Taker { constructor() : super(currentState == State.STARTED) } }
    fun localClassDelegate() = runTest { class C(l: List<Int>) : List<Int> by (if (currentState == State.STARTED) l else l) }
    fun objectLiteral() = runTest { println(object : Runnable { override fun run() { currentState = State.STARTED } }) }
    fun objectSuper() = runTest { println(object : Taker(currentState == State.STARTED) {}) }
    fun objectInit() = runTest { println(object { init { currentState = State.STARTED } }) }
    fun objectProperty() = runTest { println(object { val x = currentState == State.STARTED }) }
    fun whenGuard(a: Any) = runTest { when (a) { is String if currentState == State.STARTED -> println() } }
    fun whenSubject() = runTest { when (currentState == State.STARTED) { true -> println() else -> {} } }
    fun whenSubjectVal() = runTest { when (val x = currentState == State.STARTED) { true -> println(x) else -> {} } }
    fun whenBranch(a: Any) = runTest { when (a) { is String -> currentState = State.STARTED } }
    fun whenConditionValue(a: Boolean) = runTest { when (a) { currentState == State.STARTED -> println() } }
    fun whenConditionIn(a: Boolean) = runTest { when (a) { in listOf(currentState == State.STARTED) -> println() } }
    fun ifBranch(a: Boolean) = runTest { if (a) currentState = State.STARTED }
    fun elvis(a: String?) = runTest { a ?: run { currentState = State.STARTED } }
    fun elvisValue(a: Boolean?) = runTest { println(a ?: (currentState == State.STARTED)) }
    fun safeCall(a: String?) = runTest { a?.let { currentState = State.STARTED } }
    fun isCheck() = runTest { println((currentState == State.STARTED) is Boolean) }
    fun inCheck() = runTest { println((currentState == State.STARTED) in listOf(true)) }
    fun cast() = runTest { println((currentState == State.STARTED) as Any) }
    fun labeled() = runTest { a@ while (true) { currentState = State.STARTED; break@a } }
    fun annotation() = runTest { @Marked(currentState == State.STARTED) val x = 1 }
    fun annotated() = runTest { @Marked(true) currentState = State.STARTED }
    fun calledLambda() = runTest { { currentState = State.STARTED }() }
    fun calledResult() = runTest { function(currentState == State.STARTED)() }
    fun tried() = runTest { try { println() } catch (e: Exception) { currentState = State.STARTED } }
    fun finallyBlock() = runTest { try { println() } finally { currentState = State.STARTED } }
    fun loopRange() = runTest { for (x in listOf(currentState == State.STARTED)) println(x) }
    fun assignment() = runTest { var x = true; x = currentState == State.STARTED }
    fun augmented() = runTest { var x = ""; x += currentState == State.STARTED }
    fun arrayAssignment(a: BooleanArray) = runTest { a[0] = currentState == State.STARTED }
    fun arrayIndex(a: MutableMap<Boolean, Int>) = runTest { a[currentState == State.STARTED] = 1 }
    fun postfix(a: Array<Int>) = runTest { a[if (currentState == State.STARTED) 0 else 1]++ }
    fun callable() = runTest { println((currentState == State.STARTED)::toString) }
    fun collection() = runTest { println(listOf(1, 2).filter { currentState == State.STARTED }) }
    fun infix() = runTest { println((currentState == State.STARTED) to 1) }
    fun dead() = runTest { return@runTest; currentState = State.STARTED }
}

class More {
    private var currentState = State.CREATED

    fun localClassLazy() = runTest { class C { val x by lazy { currentState == State.STARTED } } }
    fun localClassPrivateGetter() = runTest { class C { private val x get() = currentState == State.STARTED } }
    fun localClassSetter() = runTest { class C { var x = 1; set(v) { currentState = State.STARTED } } }
    fun localClassSecondaryDefault() = runTest { class C { constructor(b: Boolean = currentState == State.STARTED) } }
    fun localClassInner() = runTest { class C { inner class D { fun f() { currentState = State.STARTED } } } }
    fun localClassExtension() = runTest { class C { fun String.f() { currentState = State.STARTED } } }
    fun localClassMethodDefault() = runTest { class C { fun f(b: Boolean = currentState == State.STARTED) = 1 } }
    fun localClassAnnotation() = runTest { @Marked(currentState == State.STARTED) class C }
    fun localFunctionAnnotation() = runTest { @Marked(currentState == State.STARTED) fun f() {} }
    fun expressionAnnotation() = runTest { println(@Marked(currentState == State.STARTED) 1) }
    fun destructuredLoop() = runTest { for ((a, b) in listOf(Pair(currentState == State.STARTED, 1))) println(a) }
    fun invokedChain() = runTest { (function(currentState == State.STARTED))() }
    fun invokedMember() = runTest { listOf(function(currentState == State.STARTED))[0]() }
    fun invokedArgument(f: (Boolean) -> (Int) -> Unit) = runTest { f(true)(if (currentState == State.STARTED) 1 else 2) }
    fun guardElse(a: Any) = runTest { when (a) { is String if a == "" -> println() else if currentState == State.STARTED -> println() else -> {} } }
    fun whenIs(a: Any) = runTest { when (currentState == State.STARTED) { is Boolean -> println() } }
    fun ifCondition() = runTest { if (currentState == State.STARTED) println() }
    fun ifElse(a: Boolean) = runTest { if (a) println() else currentState = State.STARTED }
    fun doWhile() = runTest { do println() while (currentState == State.STARTED) }
    fun whileCondition() = runTest { while (currentState == State.STARTED) println() }
    fun arrayAugmented(a: IntArray) = runTest { a[if (currentState == State.STARTED) 0 else 1] += 1 }
    fun anonymousDefault() = runTest { val f = fun(b: Boolean) { println(currentState == State.STARTED) } }
    fun stringMember() = runTest { println("${listOf(currentState == State.STARTED).size}") }
    fun invokedString() = runTest { "x"(if (currentState == State.STARTED) 1 else 2) }
    private operator fun String.invoke(a: Int) = println(a)
}
