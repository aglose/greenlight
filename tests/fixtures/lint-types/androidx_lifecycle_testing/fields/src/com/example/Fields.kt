@file:Suppress("unused")

package com.example

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.runTest

class PrivateVar {
    private var currentState = State.CREATED
    fun implicit() = runTest { currentState = State.STARTED }
    fun qualified() = runTest { this@PrivateVar.currentState = State.STARTED }
}

class PrivateLateinit {
    private lateinit var currentState: State
    fun test() = runTest { currentState = State.STARTED }
}

class PublicLateinit {
    lateinit var currentState: State
    fun test() = runTest { currentState = State.STARTED }
}

class InternalVar {
    internal var currentState = State.CREATED
    fun test() = runTest { currentState = State.STARTED }
}

open class ProtectedVar {
    protected var currentState = State.CREATED
    fun test() = runTest { currentState = State.STARTED }
}

class PrivateSet {
    var currentState = State.CREATED
        private set
    fun test() = runTest { currentState = State.STARTED }
}

class CustomSetter {
    private var currentState = State.CREATED
        set(value) { println(value); field = value }
    fun test() = runTest { currentState = State.STARTED }
}

class CustomGetter {
    private var currentState = State.CREATED
        get() { println("x"); return field }
    fun test() = runTest { currentState = State.STARTED }
}

class CustomBoth {
    private var currentState: State
        get() = State.CREATED
        set(value) { println(value) }
    fun test() = runTest { currentState = State.STARTED }
}

class BareAccessors {
    private var currentState = State.CREATED
        get
        set
    fun test() = runTest { currentState = State.STARTED }
}

class JvmFieldVar {
    @JvmField var currentState = State.CREATED
    fun test() = runTest { currentState = State.STARTED }
}

open class JvmFieldProtected {
    @JvmField protected var currentState = State.CREATED
    fun test() = runTest { currentState = State.STARTED }
}

class JvmFieldFq {
    @kotlin.jvm.JvmField internal var currentState = State.CREATED
    fun test() = runTest { currentState = State.STARTED }
}

class CtorPrivate(private var currentState: State) {
    fun test() = runTest { currentState = State.STARTED }
}

class CtorPublic(var currentState: State) {
    fun test() = runTest { currentState = State.STARTED }
}

class CtorJvmField(@JvmField var currentState: State) {
    fun test() = runTest { currentState = State.STARTED }
}

class Delegated {
    private var currentState by mutableMapOf<String, State>()
    fun test() = runTest { currentState = State.STARTED }
}

class InCompanion {
    fun test() = runTest { currentState = State.STARTED }
    fun testQualified() = runTest { InCompanion.currentState = State.STARTED }

    companion object {
        private var currentState = State.CREATED
    }
}

class InCompanionPublic {
    fun test() = runTest { currentState = State.STARTED }

    companion object {
        var currentState = State.CREATED
    }
}

class InCompanionJvmStatic {
    fun test() = runTest { currentState = State.STARTED }

    companion object {
        @JvmStatic private var currentState = State.CREATED
    }
}

object InObject {
    private var currentState = State.CREATED
    fun test() = runTest { currentState = State.STARTED }
}

object InObjectJvmField {
    @JvmField var currentState = State.CREATED
}

fun setsObject() = runTest { InObjectJvmField.currentState = State.STARTED }

open class Base {
    @JvmField var currentState = State.CREATED
}

class Derived : Base() {
    fun implicit() = runTest { currentState = State.STARTED }
    fun viaSuper() = runTest { super.currentState = State.STARTED }
    fun viaThis() = runTest { this@Derived.currentState = State.STARTED }
}

class Generic<T> {
    private var currentState: Any? = null
    fun test() = runTest { currentState = State.STARTED }
}

class Outer {
    private var currentState = State.CREATED

    inner class Inner {
        fun test() = runTest { currentState = State.STARTED }
        fun testOuter() = runTest { this@Outer.currentState = State.STARTED }
    }

    class Nested {
        private var currentState = State.CREATED
        fun test() = runTest { currentState = State.STARTED }
        fun other(o: Outer) = runTest { o.currentState = State.STARTED }
    }
}

private class PrivateClass {
    var currentState = State.CREATED
    fun test() = runTest { currentState = State.STARTED }
}

fun parameter(currentState: State) = runTest { if (currentState == State.STARTED) println() }

fun loop(states: List<State>) = runTest { for (currentState in states) if (currentState == State.STARTED) println() }

fun insideObject() = runTest {
    val o = object {
        private var currentState = State.CREATED
        fun set() { currentState = State.STARTED }
    }
    o.set()
}

fun insidePublicObject() = runTest {
    val o = object {
        var currentState = State.CREATED
    }
    o.currentState = State.STARTED
}

fun insideLocalClass() = runTest {
    class Local {
        private var currentState = State.CREATED
        fun set() { currentState = State.STARTED }
    }
    Local().set()
}

fun insideLocalJvmField() = runTest {
    class Local {
        @JvmField var currentState = State.CREATED
    }
    Local().currentState = State.STARTED
}

enum class Named { currentState, other }

fun enumEntry() = runTest { if (Named.currentState == State.STARTED) println() }
