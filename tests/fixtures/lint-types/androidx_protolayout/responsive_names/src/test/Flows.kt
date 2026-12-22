package test

import android.content.Context
import android.os.Build
import androidx.wear.protolayout.DeviceParametersBuilders
import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.LayoutElementBuilders
import androidx.wear.protolayout.LayoutElementBuilders.LayoutElement
import androidx.wear.protolayout.material.layouts.*
import androidx.wear.protolayout.material.layouts.PrimaryLayout.*

open class Tiles(protected val d: DeviceParameters) {
    protected open val responsive = true
    open fun isResponsive() = true
    private val DEBUG = true

    companion object {
        private const val RESPONSIVE = true
        const val TEXT = "a"
        private val flags = mapOf("a" to true)
        internal val LAZY = true
    }

    open fun layout(ctx: Context): LayoutElement {
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(RESPONSIVE)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(Tiles.RESPONSIVE)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(LAZY)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(responsive)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(isResponsive())
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(DEBUG)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(flags["a"] ?: true)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(TEXT == "a")
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(TEXT.isNotEmpty())
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(Build.VERSION.SDK_INT >= 33)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(Build.VERSION_CODES.R == 30)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(DeviceParametersBuilders.SCREEN_SHAPE_ROUND == 1)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(d.screenShape == DeviceParametersBuilders.SCREEN_SHAPE_ROUND)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled('a' == 'a')
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(1L > 0)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(1 != 2)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(1 === 1)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(-1 < 0)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(true xor false)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(TEXT.length > 0)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(ctx.resources.getBoolean(3))
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(ctx.isRestricted)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(!ctx.isRestricted)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(ctx.isRestricted || true)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(null == null)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(ctx != null)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(true.also { println(it) })
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(true.let { it })
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(run { true })
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(let { true })
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(this.responsive)
        PrimaryLayout.Builder(d).setResponsiveContentInsetEnabled(this@Tiles.responsive && DEBUG)
        return Builder(d).build()
    }
}

class Sub(d: DeviceParameters, private val on: Boolean = true) : Tiles(d) {
    override val responsive get() = true
    val self = PrimaryLayout.Builder(super.d).setResponsiveContentInsetEnabled(on)

    override fun layout(ctx: Context): LayoutElement {
        val b = Builder(d)
        super.layout(ctx)
        b.setResponsiveContentInsetEnabled(responsive)
        val c = Builder(d).setResponsiveContentInsetEnabled(super.responsive)
        val e = Builder(d).setResponsiveContentInsetEnabled(LAZY)
        return b.build()
    }

    fun local(): LayoutElement {
        fun make(p: Builder = Builder(d)): Builder { p.setResponsiveContentInsetEnabled(true); return p }
        val x = object { val b = Builder(d); fun f() = b.setResponsiveContentInsetEnabled(true) }
        val y = object : Tiles(d) { val q = Builder(d).setResponsiveContentInsetEnabled(true); override fun layout(ctx: Context) = Builder(d).build() }
        class L { val b = Builder(d).also { it.setResponsiveContentInsetEnabled(true) } }
        val list = buildList { add(Builder(d)); add(Builder(d).setResponsiveContentInsetEnabled(true)) }
        list.forEach { it.setResponsiveContentInsetEnabled(true) }
        val lam: (DeviceParameters) -> Builder = { p -> Builder(p).setResponsiveContentInsetEnabled(true) }
        val lam2: (DeviceParameters) -> Builder = { p -> val r = Builder(p); r.setResponsiveContentInsetEnabled(true); r }
        val lam3 = fun DeviceParameters.() = Builder(this)
        return make().build()
    }

    fun labels(on: Boolean): Builder {
        val a = run label@{ if (on) return@label Builder(d); Builder(d).setResponsiveContentInsetEnabled(true) }
        a.setResponsiveContentInsetEnabled(true)
        listOf(1).forEach each@{ val b = Builder(d); if (on) return@each; b.setResponsiveContentInsetEnabled(true) }
        val c = Builder(d)
        return c.apply { if (on) return this; setResponsiveContentInsetEnabled(true) }
    }

    fun assigns(on: Boolean) {
        var a: Builder = Builder(d)
        if (on) a = Builder(d)
        a.setResponsiveContentInsetEnabled(true)
        var b = Builder(d)
        b = a
        b.setResponsiveContentInsetEnabled(true)
        val c = Builder(d)
        val e = c.setContent(PrimaryLayout.Builder(d).build()).setResponsiveContentInsetEnabled(true)
        val f = Builder(d).setPrimaryChipContent(EdgeContentLayout.Builder(d).setResponsiveContentInsetEnabled(false).build())
        f.setResponsiveContentInsetEnabled(true).setResponsiveContentInsetEnabled(on)
        val g = Builder(d).apply { setContent(EdgeContentLayout.Builder(d).apply { setResponsiveContentInsetEnabled(true) }.build()) }
        val h = Builder(d).apply { setContent(EdgeContentLayout.Builder(d).apply { this@apply.setResponsiveContentInsetEnabled(true) }.build()) }
        val i = Builder(d).apply outer@{ setContent(EdgeContentLayout.Builder(d).apply { this@outer.setResponsiveContentInsetEnabled(true) }.build()) }
        val j: Any = Builder(d)
        if (j is Builder) j.setResponsiveContentInsetEnabled(true)
        val k = Builder(d)
        when (val m = k) { is Builder -> m.setResponsiveContentInsetEnabled(true) }
        val n = Builder(d); val o = Pair(n, n); o.first.setResponsiveContentInsetEnabled(true)
        val p = Builder(d); p.apply { this.setContent(p.build()) }; p.run { setResponsiveContentInsetEnabled(true) }
        val q = Builder(d); synchronized(q) { q.setResponsiveContentInsetEnabled(true) }
        val r = Builder(d).runCatching { setResponsiveContentInsetEnabled(true) }.getOrThrow()
        val s = requireNotNull(Builder(d)).setResponsiveContentInsetEnabled(true)
        val t = checkNotNull(Builder(d).setResponsiveContentInsetEnabled(true))
        val u = Builder(d) ; u . setResponsiveContentInsetEnabled ( true )
        val v = Builder(d)
            // a comment
            /* another */ .setResponsiveContentInsetEnabled(/* on */ true)
        val w = Builder(d) as Any as Builder; w.setResponsiveContentInsetEnabled(true)
        val x = sequenceOf(Builder(d)).first().setResponsiveContentInsetEnabled(true)
        val y = lazyOf(Builder(d)).value.setResponsiveContentInsetEnabled(true)
        val z = Builder(d).setContent(Builder(d).build()).let { b2 -> b2.setResponsiveContentInsetEnabled(true).build() }
    }
}

inline fun Tiles.scoped(b: Builder, f: Builder.() -> Unit) = b.f()

inline fun Builder.configure(f: Builder.() -> Unit): Builder { f(); return this }

fun usesScoped(t: Tiles, d: DeviceParameters) {
    t.scoped(Builder(d)) { setResponsiveContentInsetEnabled(true) }
    Builder(d).configure { setResponsiveContentInsetEnabled(true) }
    Builder(d).configure { setResponsiveContentInsetEnabled(true) }.setResponsiveContentInsetEnabled(true)
    val b = Builder(d)
    b.configure { b.setResponsiveContentInsetEnabled(true) }
    val c = Builder(d)
    t.scoped(c) { setResponsiveContentInsetEnabled(true) }
    val e = Builder(d)
    e.let { t.scoped(it) { setResponsiveContentInsetEnabled(true) } }
}
