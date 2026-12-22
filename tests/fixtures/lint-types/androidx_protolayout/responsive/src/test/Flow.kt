package test

import androidx.wear.protolayout.LayoutElementBuilders.LayoutElement
import androidx.wear.protolayout.LayoutElementBuilders.Spacer
import androidx.wear.protolayout.material.layouts.EdgeContentLayout
import androidx.wear.protolayout.material.layouts.PrimaryLayout

const val ON = true
const val OFF = false
val PROP_ON = true

fun content(): LayoutElement = Spacer.Builder().build()

fun take(l: LayoutElement) {}

fun takeBuilder(b: PrimaryLayout.Builder) {}

fun takeBoth(b: PrimaryLayout.Builder, c: PrimaryLayout.Builder) {}

fun <T> block(f: () -> T): T = f()

// --- what the argument evaluates to
fun args(flag: Boolean) {
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(ON).build() // silent
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(OFF).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(PROP_ON).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(!OFF).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(!false).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled((true)).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true && true).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(1 < 2).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(flag).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(flag || true).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(if (flag) true else false).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(if (true) true else false).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(flag == true).build()
    val local = true
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(local).build()
    val copy = local
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(copy).build()
    var changed = true
    changed = flag
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(changed).build()
    var changedTo = false
    changedTo = true
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(changedTo).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(isOn()).build()
}

fun isOn() = true

// --- local variables, reassignment, branches
fun localThenSet() {
    val b = PrimaryLayout.Builder(params)
    b.setContent(content())
    b.setResponsiveContentInsetEnabled(true)
    b.build()
}

fun localNeverSet() {
    val b = PrimaryLayout.Builder(params)
    b.setContent(content())
    b.build()
}

fun setOnAnother() {
    val b = PrimaryLayout.Builder(params)
    val c = PrimaryLayout.Builder(params)
    c.setResponsiveContentInsetEnabled(true)
    b.build()
}

fun setInOneBranch(flag: Boolean) {
    val b = PrimaryLayout.Builder(params)
    if (flag) {
        b.setResponsiveContentInsetEnabled(true)
    }
    b.build()
}

fun setInBothBranches(flag: Boolean) {
    val b = PrimaryLayout.Builder(params)
    if (flag) b.setResponsiveContentInsetEnabled(true) else b.setResponsiveContentInsetEnabled(false)
    b.build()
}

fun falseThenTrue() {
    val b = PrimaryLayout.Builder(params)
    b.setResponsiveContentInsetEnabled(false)
    b.setResponsiveContentInsetEnabled(true)
}

fun chainAfterOthers() {
    PrimaryLayout.Builder(params)
        .setPrimaryLabelTextContent(content())
        .setContent(content())
        .setResponsiveContentInsetEnabled(true)
        .setSecondaryLabelTextContent(content())
        .build()
}

fun afterBuild() {
    val l = PrimaryLayout.Builder(params).build()
    PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true)
    take(l)
}

fun ifValue(flag: Boolean) {
    val b = if (flag) PrimaryLayout.Builder(params) else PrimaryLayout.Builder(params).setContent(content())
    b.setResponsiveContentInsetEnabled(true)
}

fun whenValue(n: Int) {
    val b = when (n) {
        0 -> PrimaryLayout.Builder(params)
        else -> PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true)
    }
    b.setResponsiveContentInsetEnabled(true)
}

fun reassigned() {
    var b = PrimaryLayout.Builder(params)
    b = b.setContent(content())
    b = b.setResponsiveContentInsetEnabled(true)
    b.build()
}

fun replaced() {
    var b = PrimaryLayout.Builder(params)
    b = PrimaryLayout.Builder(params)
    b.setResponsiveContentInsetEnabled(true)
}

fun expressionBody() = PrimaryLayout.Builder(params).build()

fun expressionBodySet() = PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true).build()

// --- inside another call: only that call is looked at
fun inCall() {
    take(PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true).build())
    take(PrimaryLayout.Builder(params).build())
    takeBuilder(PrimaryLayout.Builder(params))
    takeBoth(PrimaryLayout.Builder(params), PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true))
}

fun inLambda() {
    block { PrimaryLayout.Builder(params) }.setResponsiveContentInsetEnabled(true)
    block { PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true) }
    block {
        val b = PrimaryLayout.Builder(params)
        b.setResponsiveContentInsetEnabled(true)
        b.build()
    }
    val r = Runnable { PrimaryLayout.Builder(params).build() }
    r.run()
}

fun inFunctionValue() {
    val f = { PrimaryLayout.Builder(params).build() }
    val g = fun(): PrimaryLayout = PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true).build()
    f()
    g()
}

fun scopeFunctions() {
    PrimaryLayout.Builder(params).apply { setResponsiveContentInsetEnabled(true) }.build()
    PrimaryLayout.Builder(params).apply { setContent(content()) }.build()
    PrimaryLayout.Builder(params).also { it.setResponsiveContentInsetEnabled(true) }.build()
    PrimaryLayout.Builder(params).let { it.setResponsiveContentInsetEnabled(true).build() }
    PrimaryLayout.Builder(params).run { setResponsiveContentInsetEnabled(true).build() }
    with(PrimaryLayout.Builder(params)) { setResponsiveContentInsetEnabled(true).build() }
    with(PrimaryLayout.Builder(params)) { setContent(content()).build() }
    val b = run { PrimaryLayout.Builder(params) }
    b.setResponsiveContentInsetEnabled(true)
}

fun PrimaryLayout.Builder.responsive(): PrimaryLayout.Builder = setResponsiveContentInsetEnabled(true)

fun viaExtension() {
    PrimaryLayout.Builder(params).responsive().build()
    PrimaryLayout.Builder(params).responsive().setResponsiveContentInsetEnabled(true).build()
}

fun nullable(flag: Boolean) {
    val b: PrimaryLayout.Builder? = if (flag) PrimaryLayout.Builder(params) else null
    b?.setResponsiveContentInsetEnabled(true)
    b!!.build()
}

fun methodReference() {
    val b = PrimaryLayout.Builder(params)
    listOf(true).forEach(b::setResponsiveContentInsetEnabled)
}

fun edge(flag: Boolean) {
    val e = EdgeContentLayout.Builder(params)
    e.setContent(content())
    if (flag) e.setResponsiveContentInsetEnabled(true)
    EdgeContentLayout.Builder(params).setResponsiveContentInsetEnabled(flag).build()
    EdgeContentLayout.Builder(params).apply { setResponsiveContentInsetEnabled(true) }
}
