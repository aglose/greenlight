package test

import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.LayoutElementBuilders.LayoutElement
import androidx.wear.protolayout.material.layouts.EdgeContentLayout
import androidx.wear.protolayout.material.layouts.PrimaryLayout

val params = DeviceParameters.Builder().build()

const val ON = true
const val OFF = false
var topVar = true
val topLater: Boolean = OFF
val topGetter: Boolean get() = true

open class Holder(val b: PrimaryLayout.Builder? = null)

class Twin(val n: Int = 1) : Holder(PrimaryLayout.Builder(params))

class NoTwin(val n: Int) : Holder(PrimaryLayout.Builder(params)) {
    init {
        PrimaryLayout.Builder(params).build()
    }
}

class SecondaryOnly {
    init {
        PrimaryLayout.Builder(params).build()
    }

    constructor(n: Int)
}

@JvmInline
value class Wrapped(val n: Int) {
    init {
        PrimaryLayout.Builder(params).build()
    }

    fun member() = PrimaryLayout.Builder(params).build()
}

object Single : Holder(PrimaryLayout.Builder(params)) {
    init {
        PrimaryLayout.Builder(params).build()
    }
}

val literal = object : Holder(PrimaryLayout.Builder(params)) {
    init {
        PrimaryLayout.Builder(params).build()
    }

    val x = PrimaryLayout.Builder(params)

    fun f() {
        x.setResponsiveContentInsetEnabled(true)
        val y = PrimaryLayout.Builder(params)
        y.setResponsiveContentInsetEnabled(true)
    }
}

val literalSet = object : Holder(PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true)) {}

class Arguments(val enabled: Boolean, plain: Boolean) {
    val member = true
    val memberFalse = false
    var memberVar = true
    private val privateMember = true
    private var privateVar = true
    val late: Boolean

    init {
        late = true
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(plain)
    }

    fun use(p: Boolean, q: Boolean = true, vararg r: Boolean) {
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(enabled)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(this.enabled)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(member)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(this.member)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(memberFalse)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(!memberFalse)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(memberVar)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(!memberVar)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(privateMember)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(privateVar)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(late)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(topVar)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(topLater)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(!topLater)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(topGetter)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(p)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(!p)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(q)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(r[0])
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(p && false)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(!(p && false))
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(p && true)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(p || q)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(ON == true)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(ON != true)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(p != true)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(if (p) true else true)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(if (OFF) false else true)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(when { p -> true; else -> true })
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(run { true })
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(listOf(true)[0])
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(params.screenWidthDp > 225)
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled("a".isEmpty())
        val c = p
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(c)
        var v = false
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(v)
        v = p
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(v)
        var w = true
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(w)
        if (member) PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(member)
        val d = true
        if (d) PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(d)
        listOf(true).forEach { PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(it) }
        listOf(true).forEach { on -> PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(on) }
    }
}

fun configure(b: PrimaryLayout.Builder) {
    b.setResponsiveContentInsetEnabled(true)
}

fun escapes() {
    val b = PrimaryLayout.Builder(params)
    configure(b)
    PrimaryLayout.Builder(params).also(::configure).build()
    PrimaryLayout.Builder(params).also { configure(it) }.build()
    listOf(1).map { PrimaryLayout.Builder(params) }.forEach { it.setResponsiveContentInsetEnabled(true) }
}

fun shadows(other: PrimaryLayout.Builder) {
    val b = PrimaryLayout.Builder(params)
    other.setResponsiveContentInsetEnabled(true)
    b.build()
    PrimaryLayout.Builder(params).apply { other.setResponsiveContentInsetEnabled(true) }
    val c = PrimaryLayout.Builder(params)
    with(other) { setResponsiveContentInsetEnabled(true) }
    c.build()
    other.apply { val d = PrimaryLayout.Builder(params); setResponsiveContentInsetEnabled(true); d.build() }
}

fun nested() {
    val b = PrimaryLayout.Builder(params)
    run {
        b.setResponsiveContentInsetEnabled(true)
    }
    val c = PrimaryLayout.Builder(params)
    fun later() {
        c.setResponsiveContentInsetEnabled(true)
    }
    later()
    val d = PrimaryLayout.Builder(params)
    val e = d
    e.setResponsiveContentInsetEnabled(true)
    val f = PrimaryLayout.Builder(params).setPrimaryLabelTextContent(content())
    f.setResponsiveContentInsetEnabled(true)
    val g: Any = PrimaryLayout.Builder(params)
    (g as PrimaryLayout.Builder).setResponsiveContentInsetEnabled(true)
    val h = PrimaryLayout.Builder(params) as PrimaryLayout.Builder?
    h!!.setResponsiveContentInsetEnabled(true)
    try {
        val i = EdgeContentLayout.Builder(params)
        i.setResponsiveContentInsetEnabled(true)
    } catch (e: Exception) {
        EdgeContentLayout.Builder(params)
    }
    val j = PrimaryLayout.Builder(params)
    j.setResponsiveContentInsetEnabled(false)
    val k = PrimaryLayout.Builder(params)
    listOf(k).forEach { it.setResponsiveContentInsetEnabled(true) }
}

fun content(): LayoutElement = TODO()
