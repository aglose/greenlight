package test.importedstdlib

import android.widget.ImageView
import coil3.load
import kotlin.error

fun f(view: ImageView, url: String) {
    view.load(url) { error("the standard library's") }
    view.load(url) { ::error.invoke("a reference") }
    view.load(url) { "x".let(::error) }
}
