package last

import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService

val cond = true
val style = RemoteTextStyle()
fun other() {}

// UAST has no class that is the last statement of a branch's block.
fun last(n: Int, widget: GlanceWearWidget) {
    when (n) {
        1 -> { class L { fun f() = style.copy(fontFamily = null) } }
        2 -> { other(); class L { init { style.copy(fontFamily = null) } } }
        3 -> { @Suppress("x") class L(val a: Any? = style.copy(fontFamily = null)) }
        4 -> { class L : Exception(style.copy(fontFamily = null).toString()) }
        5 -> { class Service : GlanceWearWidgetService() { override val widget = widget } }
        6 -> { class L { inner class I { fun f() = style.copy(fontFamily = null) } } /* a comment */ }
        else -> { class L { fun f() = style.copy(fontFamily = null) }; }
    }
    run { when { cond -> { class L { fun f() = style.copy(fontFamily = null) } } } }
    when { cond -> { when { cond -> { class L { fun f() = style.copy(fontFamily = null) } } } } }
}

fun notLast(n: Int, widget: GlanceWearWidget) {
    when (n) {
        1 -> { class L { fun f() = style.copy(fontFamily = null) }; other() }
        2 -> { object : Any() { fun f() = style.copy(fontFamily = null) } }
        3 -> { fun f() = style.copy(fontFamily = null) }
        4 -> { val f = style.copy(fontFamily = null) }
        5 -> { class Service : GlanceWearWidgetService() { override val widget = widget }; other() }
        6 -> { if (cond) { class L { fun f() = style.copy(fontFamily = null) } } }
        7 -> { run { class L { fun f() = style.copy(fontFamily = null) } } }
        8 -> { fun f() { class L { fun f() = style.copy(fontFamily = null) } } }
        9 -> style.copy(fontFamily = null)
        else -> { val (a, b) = style.copy(fontFamily = null) to 1 }
    }
    try { class L { fun f() = style.copy(fontFamily = null) } } finally { class L { fun f() = style.copy(fontFamily = null) } }
    for (i in 1..n) { class L { fun f() = style.copy(fontFamily = null) } }
}
