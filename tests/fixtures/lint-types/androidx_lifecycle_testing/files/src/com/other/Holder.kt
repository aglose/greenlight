package com.other

import androidx.lifecycle.Lifecycle.State

open class Holder(@JvmField var ctorState: State = State.CREATED) {
    @JvmField var currentState = State.CREATED
    @JvmField var other = State.CREATED
}
class Plain { var currentState = State.CREATED }
class PrivateSet {
    var currentState = State.CREATED
        private set
}
class Late { lateinit var currentState: State }
class Ctor(@JvmField var currentState: State)
interface HasState { var currentState: State }
class Implemented : HasState { override var currentState = State.CREATED }
object Single { @JvmField var currentState = State.CREATED }
class WithCompanion { companion object { @JvmField var currentState = State.CREATED } }
class WithStatic { companion object { @JvmStatic var currentState = State.CREATED } }
class Internal { @JvmField internal var currentState = State.CREATED }
@JvmField var topState = State.CREATED
@JvmField val STARTED = State.STARTED
const val CREATED = 1
val RESUMED = State.RESUMED
enum class Mine { STARTED, CREATED { override fun x() = 1 }, RESUMED {}; open fun x() = 0 }
class Any2 { @JvmField var currentState: Any? = null }
object Names { const val STARTED = 1; val CREATED = 2; @JvmField val RESUMED = 3 }
