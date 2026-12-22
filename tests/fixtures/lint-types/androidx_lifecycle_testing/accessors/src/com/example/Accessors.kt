package com.example

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.runTest

class PrivateSet {
    var currentState = State.CREATED
        private set
    fun assign() = runTest { currentState = State.STARTED }
    fun read() = runTest { println(currentState == State.STARTED) }
}

class PrivateSetBody {
    var currentState = State.CREATED
        private set(value) { field = value }
    fun assign() = runTest { currentState = State.STARTED }
    fun read() = runTest { println(currentState == State.STARTED) }
}

class PrivateSetNumber {
    var currentState = 1
        private set
    private val STARTED = 1
    fun augmented() = runTest { currentState += STARTED }
}

class PrivateSetGetter {
    var currentState = State.CREATED
        get() = field
        private set
    fun assign() = runTest { currentState = State.STARTED }
    fun read() = runTest { println(currentState == State.STARTED) }
}

open class ProtectedSet {
    var currentState = State.CREATED
        protected set
    fun assign() = runTest { currentState = State.STARTED }
    fun read() = runTest { println(currentState == State.STARTED) }
}

class SetterBody {
    private var currentState = State.CREATED
        set(value) { field = value }
    fun assign() = runTest { currentState = State.STARTED }
    fun read() = runTest { println(currentState == State.STARTED) }
}

class GetterBody {
    private var currentState = State.CREATED
        get() = field
    fun assign() = runTest { currentState = State.STARTED }
    fun read() = runTest { println(currentState == State.STARTED) }
}

class GetterNumber {
    private var currentState = 1
        get() = field
    private val STARTED = 1
    fun augmented() = runTest { currentState += STARTED }
}

class SetterNumber {
    private var currentState = 1
        set(value) { field = value }
    private val STARTED = 1
    fun augmented() = runTest { currentState += STARTED }
}

class Computed {
    private val currentState get() = State.CREATED
    fun read() = runTest { println(currentState == State.STARTED) }
}

class NoInitializer(s: State) {
    private val currentState: State
    init { currentState = s }
    fun read() = runTest { println(currentState == State.STARTED) }
}

class PublicVal {
    val currentState = State.CREATED
    fun read() = runTest { println(currentState == State.STARTED) }
}

class LateinitJvm {
    @JvmField val currentState: State = State.CREATED
    private lateinit var late: State
    fun read() = runTest { println(currentState == State.STARTED) }
}

class PrivateLateinit {
    private lateinit var currentState: State
    fun read() = runTest { println(currentState == State.STARTED) }
}

interface Face {
    private val currentState get() = State.CREATED
    fun read() = runTest { println(currentState == State.STARTED) }

    companion object {
        @JvmField val currentState = State.CREATED
    }
}

fun ofFace() = runTest { println(Face.currentState == State.STARTED) }

class Annotated {
    @Suppress("x") @field:Marker private var currentState = State.CREATED
    fun assign() = runTest { currentState = State.STARTED }
}

@Target(AnnotationTarget.FIELD) annotation class Marker

class GetName {
    @get:JvmName("x") @set:JvmName("y") var currentState = State.CREATED
    fun assign() = runTest { currentState = State.STARTED }
}

open class Parent { open var currentState = State.CREATED }

class Overriding : Parent() {
    override var currentState = State.CREATED
    fun assign() = runTest { currentState = State.STARTED }
}

class CompanionConst {
    fun read() = runTest { println(currentState == STARTED) }

    companion object {
        const val currentState = 1
        internal const val STARTED = 1
    }
}

enum class Args(val n: Int) { STARTED(1), CREATED(2) { override fun toString() = "" }, currentState(3), RESUMED(4) {} }

class Holder { @JvmField var currentState: Any? = null }

fun enumArguments(h: Holder) = runTest { h.currentState = Args.STARTED }
fun enumArgumentsBody(h: Holder) = runTest { h.currentState = Args.CREATED }
fun enumEmptyBody(h: Holder) = runTest { h.currentState = Args.RESUMED }
fun enumEntryLeft() = runTest { println(Args.currentState == Args.STARTED) }

object STARTED

fun classifier(h: Holder) = runTest { h.currentState = STARTED }
fun classifierOther(h: Holder) = runTest { h.currentState = STARTED; h.currentState = State.CREATED }

class Text {
    private val currentState = "a"
    private val STARTED = "b"
    fun plus() = runTest { println(currentState + STARTED) }
    fun plusThree() = runTest { println(currentState + STARTED + "c") }
    fun compare() = runTest { println(currentState > STARTED) }
    fun labeled() = runTest { a@ println(currentState == STARTED) }
    fun labeledOperand() = runTest { println((a@ currentState) == STARTED) }
    fun labeledAssignment(h: Holder) = runTest { a@ h.currentState = STARTED }
    fun infix() = runTest { println(currentState glue STARTED) }
    fun infixUnknown() = runTest { println(currentState nowhere STARTED) }
    fun safeChain(h: Text?) = runTest { println(h?.currentState == h?.STARTED) }
    fun reference() = runTest { println(this@Text::currentState == this@Text::STARTED) }
    private infix fun String.glue(o: String) = this + o
}

fun smartCast(a: Any) = runTest { if (a is Holder) a.currentState = State.STARTED }
fun unsafeCast(a: Any) = runTest { (a as Holder).currentState = State.STARTED }
fun shadowed(h: Holder) = runTest { val h = GetName(); h.currentState = State.STARTED }
fun nullable(h: Holder?) = runTest { h.currentState = State.STARTED }
