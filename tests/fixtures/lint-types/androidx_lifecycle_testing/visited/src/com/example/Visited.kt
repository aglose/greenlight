package com.example

import androidx.lifecycle.Lifecycle.State
import kotlinx.coroutines.test.*

class Holder { @JvmField var currentState: Any? = null }
val h = Holder()
class A1 { @JvmSynthetic val x = runTest { h.currentState = State.STARTED }
    @JvmSynthetic val y = runTest { h.currentState = State.STARTED } }
class A2 { @JvmSynthetic fun x() = runTest { h.currentState = State.STARTED }
    @JvmSynthetic fun y() = runTest { h.currentState = State.STARTED } }
class A3 { @Deprecated("x", level = DeprecationLevel.HIDDEN) val x = runTest { h.currentState = State.STARTED }
    @Deprecated("x", level = DeprecationLevel.HIDDEN) val y = runTest { h.currentState = State.STARTED } }
class A4 { @Deprecated("x", level = DeprecationLevel.HIDDEN) fun x() = runTest { h.currentState = State.STARTED }
    @Deprecated("x", level = DeprecationLevel.HIDDEN) fun y() = runTest { h.currentState = State.STARTED } }
class A5 @JvmSynthetic constructor(val x: Any = runTest { h.currentState = State.STARTED },
    val y: Any = runTest { h.currentState = State.STARTED }) {
    init { runTest { h.currentState = State.STARTED } }
    init { runTest { h.currentState = State.STARTED } } }
class A6 { @get:JvmSynthetic val x get() = runTest { h.currentState = State.STARTED }
    val y @JvmSynthetic get() = runTest { h.currentState = State.STARTED }
    val z @JvmSynthetic get() = runTest { h.currentState = State.STARTED } }
class A7 { @JvmSynthetic constructor() { runTest { h.currentState = State.STARTED } }
    @JvmSynthetic constructor(a: Int) { runTest { h.currentState = State.STARTED } } }
@JvmInline value class A8(val i: Int) {
    init { runTest { h.currentState = State.STARTED } }
    constructor(s: String) : this(1) { runTest { h.currentState = State.STARTED } }
    val x get() = runTest { h.currentState = State.STARTED }
    fun y() = runTest { h.currentState = State.STARTED }
    fun z() = runTest { h.currentState = State.STARTED } }
enum class A9 { X { init { runTest { h.currentState = State.STARTED } }
    val y = runTest { h.currentState = State.STARTED }
    val z = runTest { h.currentState = State.STARTED }
    inner class Q { fun z() = runTest { h.currentState = State.STARTED } }
    fun w() = runTest { h.currentState = State.STARTED } } }
annotation class An(val x: String = "") { class N { fun y() = runTest { h.currentState = State.STARTED } } }
interface If { fun y() = runTest { h.currentState = State.STARTED }; val x get() = runTest { h.currentState = State.STARTED }; private fun z() = runTest { h.currentState = State.STARTED } }
@JvmSynthetic fun top() = runTest { h.currentState = State.STARTED }
@JvmSynthetic val topv = runTest { h.currentState = State.STARTED }
val topd by lazy { runTest { h.currentState = State.STARTED } }
@JvmName("q") fun topn() = runTest { h.currentState = State.STARTED }
@JvmSynthetic internal inline fun <reified T> topi() = runTest { h.currentState = State.STARTED }
inline fun <reified T> topj() = runTest { h.currentState = State.STARTED }
class B0 : Runnable by Runnable({ runTest { h.currentState = State.STARTED } })
open class B1(x: Any)
class B2 : B1(runTest { h.currentState = State.STARTED })
class B3 : B1 { constructor() : super(runTest { h.currentState = State.STARTED }) }
object B4 { init { runTest { h.currentState = State.STARTED } }; val y = runTest { h.currentState = State.STARTED }; const val z = 1 }
data class B5(val x: Any = runTest { h.currentState = State.STARTED })
enum class B6(val a: Any) { X(runTest { h.currentState = State.STARTED }), Y(runTest { h.currentState = State.STARTED }) }
fun loc() = runTest {
    @JvmInline value class V(val i: Int) { init { h.currentState = State.STARTED } } }
fun loc2() = runTest { class V { @JvmSynthetic val i = h.currentState == State.STARTED } }
fun loc3() = runTest { class V @JvmSynthetic constructor() { init { h.currentState = State.STARTED } } }
fun loc4() = runTest { class V { @JvmSynthetic fun x() { h.currentState = State.STARTED } } }
fun loc5() = runTest { class V { @JvmSynthetic constructor() { h.currentState = State.STARTED } } }
fun loc6() = runTest { class V { val x @JvmSynthetic get() = h.currentState == State.STARTED } }
fun loc7() = runTest { @JvmSynthetic fun x() { h.currentState = State.STARTED } }
fun loc8() = runTest { h.currentState = State.STARTED; class V { @JvmSynthetic val i = h.currentState == "" } }
fun loc9() = runTest { val o = object { @JvmSynthetic val i = h.currentState == State.STARTED } }
