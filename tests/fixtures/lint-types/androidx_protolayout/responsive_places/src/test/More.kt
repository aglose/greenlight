package test

import androidx.wear.protolayout.material.layouts.PrimaryLayout

val moreField = true
    get() = field
val moreLazy by lazy { true }
val moreLater: Boolean = OTHER_ON

enum class MoreKind(val responsive: Boolean, val on: Boolean = true) {
    YES(true),
    NO(false),
    ;

    fun use() {
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(responsive)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(on)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(this.on)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(YES.responsive)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(NO.responsive)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(YES.on)
    }
}

fun more(kind: MoreKind, other: OtherKind, nullable: OtherState?, map: Map<String, Boolean>, on: Boolean) {
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(moreField)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(moreLazy)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(moreLater)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(otherField)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(otherLazy)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(otherLater)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(MoreKind.YES.responsive)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(MoreKind.NO.responsive)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(MoreKind.YES.on)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherKind.YES.responsive)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherKind.NO.responsive)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherKind.YES.on)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(kind.responsive)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(other.responsive)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(nullable?.fixed == true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(nullable?.enabled != false)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(nullable?.isOn() == true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(nullable!!.fixed)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(nullable !is OtherState)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(1 !in 0..2)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true as? Boolean ?: false)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(on as Boolean)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(map["a"]!!)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(map["a"] == true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(map.getValue("a"))
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(booleanArrayOf(true)[0])
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(listOf(true, false)[0])
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(params.screenShape != 1)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled("a".length == 1)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled("a".trimIndent() == "a")
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled("a".uppercase() == "A")
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(on.not())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(on and true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(on or true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(on xor true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(on != false)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(java.lang.Boolean.parseBoolean("true"))
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled("true".toBoolean())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(loadOn())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(otherIsOn() == true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OtherFlags.hashCode() == 1)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(::on.name == "on")
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled("$on" == "true")
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled("a" + "b" == "ab")
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(1 + 1 == 2)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(on || !on)
    val config = load()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(config.enabled)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(config.isOn())
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(config.fixed)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(load().enabled)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(load().fixed)
    with(nullable!!) {
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(enabled)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(fixed)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(variable)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(isOn())
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(on)
    }
    for (x in listOf(true)) {
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(x)
    }
    val (a, b) = OtherData(true, true)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(a)
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(b)
    map.forEach { (k, v) -> PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(v) }
    when (val y = true) {
        else -> PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(y)
    }
    val late: Boolean
    late = true
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(late)
    val byLazy by lazy { true }
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(byLazy)
    var set = true
    set = on
    if (on) {
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(set)
    }
}

fun load(): OtherState = TODO()

fun loadOn() = true

class Child(val own: Boolean, val ownOn: Boolean = true) : OtherBase(true) {
    override val abstracted = true
    override val opened = false
    val fromDefault = ownOn

    init {
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(own)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(ownOn)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(base)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(abstracted)
    }

    fun use(child: Child, parent: OtherBase) {
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(own)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(ownOn)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(this.ownOn)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(fromDefault)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(base)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(baseOn)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(abstracted)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(opened)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(super.opened)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(fixedBase)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(changed)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(child.abstracted)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(child.opened)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(child.base)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(child.baseOn)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(parent.abstracted)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(parent.opened)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(parent.changed)
    }
}
