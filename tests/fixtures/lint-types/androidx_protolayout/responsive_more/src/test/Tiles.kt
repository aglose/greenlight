package test

import android.content.Context
import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.LayoutElementBuilders.LayoutElement
import androidx.wear.protolayout.material.CompactChip
import androidx.wear.protolayout.material.Text
import androidx.wear.protolayout.material.layouts.EdgeContentLayout
import androidx.wear.protolayout.material.layouts.PrimaryLayout

// Layouts as tiles are written.
fun primary(context: Context, device: DeviceParameters, chip: CompactChip?, label: String): LayoutElement =
    PrimaryLayout.Builder(device)
        .setResponsiveContentInsetEnabled(true)
        .setPrimaryLabelTextContent(Text.Builder(context, label).build())
        .setContent(Text.Builder(context, "a").build())
        .apply { chip?.let { setPrimaryChipContent(it) } }
        .build()

fun primaryMissing(context: Context, device: DeviceParameters, chip: CompactChip?): LayoutElement =
    PrimaryLayout.Builder(device)
        .setContent(Text.Builder(context, "a").build())
        .apply {
            if (chip != null) {
                setPrimaryChipContent(chip)
            }
        }
        .build()

fun lateInChain(context: Context, device: DeviceParameters, chip: CompactChip?): LayoutElement =
    PrimaryLayout.Builder(device)
        .setContent(Text.Builder(context, "a").build())
        .apply {
            if (chip != null) {
                setPrimaryChipContent(chip)
                setResponsiveContentInsetEnabled(true)
            }
        }
        .build()

fun inner(device: DeviceParameters) =
    PrimaryLayout.Builder(device)
        .setResponsiveContentInsetEnabled(true)
        .setContent(
            EdgeContentLayout.Builder(device)
                .setEdgeContent(content())
                .setContent(PrimaryLayout.Builder(device).build())
                .build(),
        )
        .build()

fun innerSet(device: DeviceParameters) =
    PrimaryLayout.Builder(device)
        .setContent(EdgeContentLayout.Builder(device).setResponsiveContentInsetEnabled(true).build())
        .build()

fun edgeLocal(device: DeviceParameters, large: Boolean): LayoutElement {
    val builder = EdgeContentLayout.Builder(device).setEdgeContentThickness(3f)
    if (large) {
        builder.setSecondaryLabelTextContent(content())
    }
    builder.setPrimaryLabelTextContent(content()).setResponsiveContentInsetEnabled(true).setContent(content())
    return builder.build()
}

fun returned(device: DeviceParameters, large: Boolean): PrimaryLayout.Builder {
    if (large) return PrimaryLayout.Builder(device).setResponsiveContentInsetEnabled(true)
    return PrimaryLayout.Builder(device)
}

fun early(device: DeviceParameters, large: Boolean): LayoutElement {
    val b = PrimaryLayout.Builder(device)
    if (!large) return b.build()
    return b.setResponsiveContentInsetEnabled(true).build()
}

fun elvis(device: DeviceParameters, given: PrimaryLayout.Builder?) {
    val b = given ?: PrimaryLayout.Builder(device)
    b.setResponsiveContentInsetEnabled(true)
    (given ?: PrimaryLayout.Builder(device)).setResponsiveContentInsetEnabled(true)
    (given ?: PrimaryLayout.Builder(device)).setResponsiveContentInsetEnabled(false)
}

fun branches(device: DeviceParameters, n: Int) {
    val b: PrimaryLayout.Builder
    if (n > 0) {
        b = PrimaryLayout.Builder(device)
    } else {
        b = PrimaryLayout.Builder(device).setContent(content())
    }
    b.setResponsiveContentInsetEnabled(true)
    val c = try {
        PrimaryLayout.Builder(device)
    } catch (e: Exception) {
        PrimaryLayout.Builder(device)
    }
    c.setResponsiveContentInsetEnabled(true)
    val d = if (n > 0) {
        val x = PrimaryLayout.Builder(device)
        x
    } else {
        null
    }
    d?.setResponsiveContentInsetEnabled(true)
}

fun loops(device: DeviceParameters) {
    for (i in 0..3) {
        val b = PrimaryLayout.Builder(device)
        b.setResponsiveContentInsetEnabled(true)
    }
    var c: PrimaryLayout.Builder? = null
    while (c == null) {
        c = PrimaryLayout.Builder(device)
    }
    c.setResponsiveContentInsetEnabled(true)
    var d = PrimaryLayout.Builder(device)
    d.setResponsiveContentInsetEnabled(true)
    d = PrimaryLayout.Builder(device)
    d.build()
}

fun scopes(device: DeviceParameters, large: Boolean) {
    val a = PrimaryLayout.Builder(device).apply {
        setContent(content())
        this.setResponsiveContentInsetEnabled(true)
    }
    val b = PrimaryLayout.Builder(device).also { b -> b.setResponsiveContentInsetEnabled(true) }
    val c = with(PrimaryLayout.Builder(device)) {
        setResponsiveContentInsetEnabled(false)
        build()
    }
    val d = PrimaryLayout.Builder(device).let { x -> if (large) x.setResponsiveContentInsetEnabled(true) else x }
    val e = PrimaryLayout.Builder(device).takeIf { large }?.setResponsiveContentInsetEnabled(true)
    val f = PrimaryLayout.Builder(device).run { setContent(content()) }.setResponsiveContentInsetEnabled(true)
    val g = PrimaryLayout.Builder(device).let { it.setContent(content()) }.setResponsiveContentInsetEnabled(true)
    val h = PrimaryLayout.Builder(device).apply { setContent(content()) }.also { it.setResponsiveContentInsetEnabled(true) }
    val i = PrimaryLayout.Builder(device).apply { this@apply.setResponsiveContentInsetEnabled(true) }
    val j = PrimaryLayout.Builder(device).apply { run { setResponsiveContentInsetEnabled(true) } }
    val k = PrimaryLayout.Builder(device).apply { apply { setResponsiveContentInsetEnabled(true) } }
    val l = PrimaryLayout.Builder(device).also { it.apply { setResponsiveContentInsetEnabled(true) } }
    val m = EdgeContentLayout.Builder(device).apply {
        PrimaryLayout.Builder(device).apply { setResponsiveContentInsetEnabled(true) }
    }
    val n = EdgeContentLayout.Builder(device).apply {
        PrimaryLayout.Builder(device).apply { this@apply.setResponsiveContentInsetEnabled(false) }
    }
}

class Tile(private val device: DeviceParameters) {
    private var builder = PrimaryLayout.Builder(device)
    private lateinit var later: PrimaryLayout.Builder

    fun assign() {
        later = PrimaryLayout.Builder(device)
        later.setResponsiveContentInsetEnabled(true)
    }

    fun assignThis() {
        this.later = PrimaryLayout.Builder(device)
        this.later.setResponsiveContentInsetEnabled(true)
    }

    fun assignFrom() {
        val b = PrimaryLayout.Builder(device)
        later = b
        b.setResponsiveContentInsetEnabled(true)
        builder = later
    }

    fun map(all: List<String>) = all.map { PrimaryLayout.Builder(device).setContent(content()).build() }

    fun mapSet(all: List<String>) = all.map { PrimaryLayout.Builder(device).setResponsiveContentInsetEnabled(true).build() }

    fun labelled(): LayoutElement {
        return run {
            return@run PrimaryLayout.Builder(device).setResponsiveContentInsetEnabled(true).build()
        }
    }

    inner class Inner {
        val b = PrimaryLayout.Builder(device).setResponsiveContentInsetEnabled(true)
        val c = PrimaryLayout.Builder(device)
    }
}

infix fun PrimaryLayout.Builder.on(b: Boolean) = this.setResponsiveContentInsetEnabled(b)

fun PrimaryLayout.Builder.setResponsive(): PrimaryLayout.Builder = apply { setResponsiveContentInsetEnabled(true) }

fun named(device: DeviceParameters) {
    PrimaryLayout.Builder(device) on true
    PrimaryLayout.Builder(device).setResponsive()
    println(PrimaryLayout.Builder(device).setResponsiveContentInsetEnabled(true))
    println("${PrimaryLayout.Builder(device).build()}")
    val list = listOf(PrimaryLayout.Builder(device), EdgeContentLayout.Builder(device))
    val pair = PrimaryLayout.Builder(device) to 3
    pair.first.setResponsiveContentInsetEnabled(true)
    val (x, y) = Pair(PrimaryLayout.Builder(device).setResponsiveContentInsetEnabled(true), 1)
    val array = arrayOf(PrimaryLayout.Builder(device))
    array[0].setResponsiveContentInsetEnabled(true)
    lateinit var z: PrimaryLayout.Builder
    z = PrimaryLayout.Builder(device)
    z.setResponsiveContentInsetEnabled(true)
}

fun content(): LayoutElement = TODO()
