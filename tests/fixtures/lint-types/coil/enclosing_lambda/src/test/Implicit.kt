package test.overloads

import android.view.View
import android.widget.ImageView
import coil3.load

fun implicit(both: Both, view: ImageView) {
    with(both.view(1)) { load("url") { error("member's result") } }
    with(both.view("a")) { load("url") { error("extension's result") } }
    with(both.view("a")) { load("url") { kotlin.error("extension's result") } }
    with(both.plain(1)) { load("url") { error("member's result") } }
    with(both.plain("a")) { load("url") { error("extension's result") } }
    both.view("a").apply { load("url") { error("extension's result") } }
    both.view("a").let { it.load("url") { error("extension's result") } }
    both.run { view("a").load("url") { error("extension's result") } }
    val shown = both.view("a")
    shown.load("url") { error("extension's result") }
    view.load("url") { error<Nothing>("type argument") }
}

private fun View.load(url: String, block: () -> Unit) = Unit
