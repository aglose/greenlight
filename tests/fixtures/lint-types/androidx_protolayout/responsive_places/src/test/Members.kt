package test

import androidx.wear.protolayout.material.layouts.PrimaryLayout

const val OWN_ON = true
const val OWN_OFF = false
val ownOn = true
val ownOff = false
var ownVar = true
val ownGetter: Boolean get() = true
val ownComputed = "a".isEmpty()

class OwnState(val enabled: Boolean, val on: Boolean = true) {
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

object OwnFlags {
    const val ON = true
    val on = true
    val off = false
    var variable = true

    @JvmField val field = true
}

data class OwnData(val responsive: Boolean, val off: Boolean = false)

interface OwnConfig {
    val responsive: Boolean

    fun responsive(): Boolean
}

fun ownMembers(state: OwnState, nullable: OwnState?, data: OwnData, config: OwnConfig) {
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OWN_ON)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OWN_OFF)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(!OWN_OFF)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(ownOn)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(ownOff)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(ownVar)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(ownGetter)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(ownComputed)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.enabled)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.on)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.fixed)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.off)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.variable)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.getter)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.copied)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.isOn())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OwnState.ON)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OwnState.OFF)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OwnState.on)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OwnFlags.ON)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OwnFlags.on)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OwnFlags.off)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OwnFlags.variable)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OwnFlags.field)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(data.responsive)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(data.off)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(config.responsive)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(config.responsive())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(config.responsive || state.fixed)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(nullable?.enabled == true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(nullable?.enabled ?: true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(nullable?.fixed ?: false)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.enabled.not())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(!state.enabled)
}

fun otherMembers(state: OtherState, nullable: OtherState?, data: OtherData, config: OtherConfig) {
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OTHER_ON)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OTHER_OFF)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(!OTHER_OFF)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(otherOn)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(otherOff)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(otherVar)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(otherGetter)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(otherComputed)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.enabled)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.on)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.fixed)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.off)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.variable)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.getter)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.copied)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.isOn())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherState.ON)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherState.OFF)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherState.on)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherFlags.ON)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherFlags.on)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherFlags.off)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherFlags.variable)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherFlags.field)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(data.responsive)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(data.off)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(config.responsive)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(config.responsive())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(config.responsive || state.fixed)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(nullable?.enabled == true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(nullable?.enabled ?: true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(nullable?.fixed ?: false)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state.enabled.not())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(!state.enabled)
}

fun literals(state: OwnState, nullable: OwnState?, data: OwnData, config: OwnConfig) {
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true.not())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(false.not())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true.and(true))
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true.or(false))
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true and true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true or false)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true.equals(true))
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(1.equals(1))
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled("a".startsWith("a"))
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled("a" == "a")
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(1 == 1)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(2 > 1)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true as Boolean)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true as Boolean?)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled((true))
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(listOf(1).isEmpty())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(params.screenShape == 1)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(params.screenWidthDp > 1 && true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled("a" in listOf("a"))
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(1 in 0..2)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(state is OwnState)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(try { true } catch (e: Exception) { false })
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled((fun() = true)())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(null ?: true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(java.lang.Boolean.TRUE)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true!!)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(kotlin.run { true })
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(setOf(true).first())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(false || state.fixed)
}

class Named(val enabled: Boolean) {
    val fixed = true

    fun use(other: Named) {
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(other.enabled)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(other.fixed)
        with(other) {
            PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(enabled)
            PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(fixed)
            PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(this.fixed)
            PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(this@Named.fixed)
        }
    }
}
