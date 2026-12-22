package test.tile

import android.content.Context
import android.annotation.SuppressLint
import android.os.Build
import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.LayoutElementBuilders
import androidx.wear.protolayout.LayoutElementBuilders.LayoutElement
import androidx.wear.protolayout.TimelineBuilders.Timeline
import androidx.wear.protolayout.material.layouts.EdgeContentLayout
import androidx.wear.protolayout.material.layouts.PrimaryLayout

private const val RESPONSIVE = true
private const val NOT_RESPONSIVE = !RESPONSIVE

class C1 @SuppressLint("ProtoLayoutPrimaryLayoutResponsive") constructor(d: DeviceParameters) { init { PrimaryLayout.Builder(d) }; val a = PrimaryLayout.Builder(d) }
open class Sp(b: Any)
class C2 @Suppress("ProtoLayoutPrimaryLayoutResponsive") constructor(d: DeviceParameters) : Sp(PrimaryLayout.Builder(d))
class C3 @Suppress("unused") constructor(d: DeviceParameters) : Sp(PrimaryLayout.Builder(d)) { init { PrimaryLayout.Builder(d) } }
class C4 @Suppress("all") constructor(d: DeviceParameters) : Sp(PrimaryLayout.Builder(d)) { init { PrimaryLayout.Builder(d) } }
class C5 @SuppressLint("Correctness") constructor(d: DeviceParameters) : Sp(PrimaryLayout.Builder(d)) { init { PrimaryLayout.Builder(d) } }

abstract class BaseTile(protected val d: DeviceParameters) {
    protected abstract val responsive: Boolean
    protected open fun builder() = PrimaryLayout.Builder(d)
    protected fun layout(f: PrimaryLayout.Builder.() -> Unit) = PrimaryLayout.Builder(d).apply(f).build()
    protected fun layout2(f: PrimaryLayout.Builder.() -> Unit) = PrimaryLayout.Builder(d).apply { f() }.build()
    protected fun layout3(f: (PrimaryLayout.Builder) -> Unit): PrimaryLayout { val b = PrimaryLayout.Builder(d); f(b); return b.build() }
    protected fun layout4() = PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(responsive).build()
}

class MyTile(d: DeviceParameters) : BaseTile(d) {
    override val responsive = true
    override fun builder() = super.builder().setResponsiveContentInsetEnabled(true)
    fun a(): LayoutElement = PrimaryLayout.Builder(d)
        .setResponsiveContentInsetEnabled(RESPONSIVE)
        .setContent(EdgeContentLayout.Builder(d).setResponsiveContentInsetEnabled(NOT_RESPONSIVE).build())
        .build()
    fun b(): LayoutElement = PrimaryLayout.Builder(d).let { b -> if (Build.VERSION.SDK_INT >= 33) b.setResponsiveContentInsetEnabled(true) else b }.build()
    fun c() = Timeline.fromLayoutElement(PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(true).build())
    fun e() = Timeline.fromLayoutElement(PrimaryLayout.Builder(d).apply { setResponsiveContentInsetEnabled(true) }.build())
    fun f() = LayoutElementBuilders.Box.Builder().addContent(PrimaryLayout.Builder(d).also { it.setResponsiveContentInsetEnabled(true) }.build()).build()
    fun g() = LayoutElementBuilders.Column.Builder().apply { addContent(PrimaryLayout.Builder(d).run { setResponsiveContentInsetEnabled(true); build() }) }.build()
    fun h(): LayoutElement { val b = PrimaryLayout.Builder(d); with(b) { setResponsiveContentInsetEnabled(true); setContent(a()) }; return b.build() }
    fun i(): LayoutElement { val b = PrimaryLayout.Builder(d); b.apply { listOf(1).forEach { setResponsiveContentInsetEnabled(true) } }; return b.build() }
    fun j(): LayoutElement { var b = PrimaryLayout.Builder(d); repeat(2) { b = b.setContent(a()) }; b = b.setResponsiveContentInsetEnabled(true); return b.build() }
    fun k(): LayoutElement { val b: PrimaryLayout.Builder; b = if (responsive) PrimaryLayout.Builder(d) else PrimaryLayout.Builder(d); b.setResponsiveContentInsetEnabled(true); return b.build() }
    fun l() = when { responsive -> PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(true); else -> PrimaryLayout.Builder(d) }.build()
    fun m(on: Boolean = true) = PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(on).build()
    fun n(on: Boolean = true): LayoutElement { if (on) return PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(on).build(); return PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(!on).build() }
    fun o() { val on = responsive; PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(on); PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(this.responsive && true) }
    fun p() = arrayOf(PrimaryLayout.Builder(d)).onEach { it.setResponsiveContentInsetEnabled(true) }
    fun q() = sequence { val b = PrimaryLayout.Builder(d); yield(b); b.setResponsiveContentInsetEnabled(true) }
    fun r(): PrimaryLayout { val b = PrimaryLayout.Builder(d); try { b.setResponsiveContentInsetEnabled(true) } catch (e: NoSuchMethodError) { b.setContent(a()) }; return b.build() }
    fun s(x: Any?) { val b = (x as? PrimaryLayout.Builder) ?: PrimaryLayout.Builder(d); b.setResponsiveContentInsetEnabled(true) }
    fun t(x: PrimaryLayout.Builder?) { val b = x ?: run { PrimaryLayout.Builder(d) }; b.setResponsiveContentInsetEnabled(true) }
    fun u() { val f = { b: PrimaryLayout.Builder -> b.setResponsiveContentInsetEnabled(true) }; f(PrimaryLayout.Builder(d)); val b = PrimaryLayout.Builder(d); f(b); f.invoke(b) }
    fun v() { val b = PrimaryLayout.Builder(d); val c = b.setPrimaryLabelTextContent(a()); val e = c.setSecondaryLabelTextContent(a()); e.setResponsiveContentInsetEnabled(true); b.build() }
    fun w() { val b = PrimaryLayout.Builder(d); b.setResponsiveContentInsetEnabled(true); b.setResponsiveContentInsetEnabled(enabled = false) }
}
class Hold { lateinit var b: PrimaryLayout.Builder; fun a(d: DeviceParameters) { b = PrimaryLayout.Builder(d); with(b) { setResponsiveContentInsetEnabled(true) } }; fun c(d: DeviceParameters) { b = PrimaryLayout.Builder(d); b.let { it.setResponsiveContentInsetEnabled(true) } }
  fun e(h: Hold, d: DeviceParameters) { h.b = PrimaryLayout.Builder(d); h.b.setResponsiveContentInsetEnabled(true); this.b = PrimaryLayout.Builder(d).also { b = it }; b.setResponsiveContentInsetEnabled(true) } }
