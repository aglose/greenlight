@file:Quiet("ProtoLayoutPrimaryLayoutResponsive")

package test.quiet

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

