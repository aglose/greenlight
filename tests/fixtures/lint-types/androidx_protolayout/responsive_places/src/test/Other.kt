package test

const val OTHER_ON = true
const val OTHER_OFF = false
val otherOn = true
val otherOff = false
var otherVar = true
val otherGetter: Boolean get() = true
val otherComputed = "a".isEmpty()

class OtherState(val enabled: Boolean, val on: Boolean = true) {
    val fixed = true
    val off = false
    var variable = true
    val getter: Boolean get() = true
    val copied = enabled

    fun isOn() = true

    companion object {
        const val ON = true
        const val OFF = false
        val on = true
    }
}

object OtherFlags {
    const val ON = true
    val on = true
    val off = false
    var variable = true

    @JvmField val field = true
}

data class OtherData(val responsive: Boolean, val off: Boolean = false)

interface OtherConfig {
    val responsive: Boolean

    fun responsive(): Boolean
}

val otherField = true
    get() = field
val otherLazy by lazy { true }
val otherLater: Boolean = OTHER_ON

enum class OtherKind(val responsive: Boolean, val on: Boolean = true) {
    YES(true),
    NO(false),
}

abstract class OtherBase(val base: Boolean, val baseOn: Boolean = true) {
    abstract val abstracted: Boolean
    open val opened = true
    protected val fixedBase = true
    var changed = true
}

fun otherIsOn() = true
