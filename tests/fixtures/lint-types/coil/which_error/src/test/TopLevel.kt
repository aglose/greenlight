package test.toplevel

import android.widget.ImageView
import coil3.load

fun error(message: String, tag: Int) = Unit
fun error(number: Long): Nothing = throw IllegalArgumentException()

fun f(view: ImageView, url: String) {
    view.load(url) { error("one argument") }
    view.load(url) { error("two", 1) }
    view.load(url) { error(1L) }
    view.load(url) { error(1) }
}
