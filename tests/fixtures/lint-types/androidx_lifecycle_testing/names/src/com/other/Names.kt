package com.other
import androidx.lifecycle.Lifecycle.State
class Ren { @JvmField var currentState: Any? = null; companion object { private var currentState = 1; @JvmField val STARTED = 1 } }
class Ren2 { @JvmField var currentState: Any? = null; companion object { @JvmField var currentState: Any? = 1 } }
class Ren3 { @JvmField var currentState: Any? = null; companion object { val currentState: Int get() = 1 } }
class Ren4 { @JvmField var currentState: Any? = null; companion object { fun currentState() = 1; val STARTED get() = 1 } }
class Ren5 { @JvmField var currentState: Any? = null; companion object { val currentState by lazy { 1 } } }
class Ren6 { @JvmField var currentState: Any? = null; companion object { const val currentState = 1 } }
class Ren7 { @JvmField var currentState: Any? = null; object Other { @JvmField var currentState: Any? = null; @JvmField var STARTED = 1 } }
enum class En { STARTED, CREATED; companion object { @JvmField val STARTED = 1 } }
enum class Entry { STARTED { }, RESUMED, currentState }
interface If { companion object { @JvmField val currentState = 1; const val STARTED = 1 } }
sealed class Se { @JvmField protected var currentState: Any? = null; class A : Se() { fun g(h: Se) = h } }
annotation class An { companion object { const val currentState = "a"; const val STARTED = "a" } }
data class Da(@JvmField var currentState: Any?, @JvmField val STARTED: Int)
@JvmInline value class Va(private val currentState: Int) { companion object { const val STARTED = 1 } }
object Ob { @JvmField var currentState: Any? = null; @JvmStatic var STARTED = 1; @JvmField val RESUMED = 1 }
typealias Sx = State
typealias Rx = Ren4
open class Gene<T> { @JvmField var currentState: T? = null }
class GeneA : Gene<State>()
