package test

import android.annotation.SuppressLint as Quiet
import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.material.layouts.EdgeContentLayout.Builder as Edge
import androidx.wear.protolayout.material.layouts.PrimaryLayout as Primary
import kotlin.Suppress as Hush
import kotlin.also as too
import kotlin.apply as conf
import kotlin.let as map1
import kotlin.run as go
import kotlin.with as using

typealias PB = androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder

typealias Flag = Boolean

fun r1(d: DeviceParameters) {
    Edge(d).conf { setResponsiveContentInsetEnabled(true) }
    Primary.Builder(d).too { it.setResponsiveContentInsetEnabled(true) }
    PB(d).map1 { it.setResponsiveContentInsetEnabled(true) }
    PB(d).go { setResponsiveContentInsetEnabled(true) }
    using(PB(d)) { setResponsiveContentInsetEnabled(true) }
    val a = PB(d)
    a.conf { setResponsiveContentInsetEnabled(true) }
    val b = PB(d)
    using(b) { setResponsiveContentInsetEnabled(true) }
    val c = PB(d).conf { }.setResponsiveContentInsetEnabled(true)
    val e = PB(d).conf { setResponsiveContentInsetEnabled(false) }
    val g = PB(d).conf { }
    Edge(d)
    PB(d)
}

@Quiet("ProtoLayoutPrimaryLayoutResponsive") fun r2(d: DeviceParameters) = PB(d)

@Hush("ProtoLayoutPrimaryLayoutResponsive") fun r3(d: DeviceParameters) = PB(d)

fun r4(d: DeviceParameters) = @Hush("ProtoLayoutPrimaryLayoutResponsive") PB(d)

const val ON: Flag = true

fun r5(d: DeviceParameters, on: Flag = true) {
    PB(d).setResponsiveContentInsetEnabled(ON)
    PB(d).setResponsiveContentInsetEnabled(on)
    val x: PB
    x = PB(d)
    x.setResponsiveContentInsetEnabled(true)
    val y: PB? = PB(d)
    y?.setResponsiveContentInsetEnabled(true)
    y!!.setContent(PB(d).build())
    val z = PB(d); val w = z; w.setResponsiveContentInsetEnabled(true)
    val (p, q) = PB(d) to PB(d)
    p.setResponsiveContentInsetEnabled(true)
    val v by lazy { PB(d) }
    v.setResponsiveContentInsetEnabled(true)
    return Unit.also { PB(d).setResponsiveContentInsetEnabled(true) }
}

class R6(d: DeviceParameters, val b: PB = PB(d)) {
    val f = PB(d)
    val g = PB(d).conf { setResponsiveContentInsetEnabled(true) }
    var h: PB = PB(d).also { x -> x.setResponsiveContentInsetEnabled(true) }

    init { f.setResponsiveContentInsetEnabled(true); b.setResponsiveContentInsetEnabled(true) }

    companion object {
        @JvmStatic fun s(d: DeviceParameters) = PB(d)
        @JvmStatic fun t(d: DeviceParameters) = PB(d).setResponsiveContentInsetEnabled(true)
        @JvmStatic fun u(d: DeviceParameters): PB { val b = PB(d); b.setResponsiveContentInsetEnabled(true); return b }
    }
}

inline fun <T> T.apply(f: T.() -> Unit): T { f(); return this }

inline fun <T> T.also(n: Int = 1, f: (T) -> Unit): T { f(this); return this }

fun r7(d: DeviceParameters) {
    PB(d).apply { setResponsiveContentInsetEnabled(true) }
    val a = PB(d).apply { }.setResponsiveContentInsetEnabled(true)
    val b = PB(d)
    b.also(2) { it.setResponsiveContentInsetEnabled(true) }
    val c = PB(d).also { x -> x.setResponsiveContentInsetEnabled(true) }
}

class PBLike { fun setResponsiveContentInsetEnabled(b: Boolean) = this }

fun r8(d: DeviceParameters, k: PBLike) {
    val a = PB(d)
    a.apply { k.setResponsiveContentInsetEnabled(true) }
    PB(d).conf { k.setResponsiveContentInsetEnabled(true) }
    with(k) { PB(d).conf { setResponsiveContentInsetEnabled(true) } }
    PB(d).conf { with(k) { setResponsiveContentInsetEnabled(true) } }
}

fun PB.on() = setResponsiveContentInsetEnabled(true)

fun PB.setResponsiveContentInsetEnabled(b: Boolean, n: Int) = this

fun r9(d: DeviceParameters) {
    PB(d).on()
    PB(d).setResponsiveContentInsetEnabled(true, 1)
    val a = PB(d); a.on()
    val b = PB(d); listOf(b).forEach { it.setResponsiveContentInsetEnabled(true) }
    val c = PB(d); fun l() { c.setResponsiveContentInsetEnabled(true) }; l()
    val e = PB(d); val f = { e.setResponsiveContentInsetEnabled(true) }; f()
    val g = PB(d); val h = g::setResponsiveContentInsetEnabled; h(true)
    val i = PB(d).takeIf { true }?.setResponsiveContentInsetEnabled(true)
    val j = (PB(d)).setResponsiveContentInsetEnabled((true))
    val k = PB(deviceParameters = d).setResponsiveContentInsetEnabled(enabled = true)
    val m = PB(d)
    m
        .setResponsiveContentInsetEnabled(true)
}
