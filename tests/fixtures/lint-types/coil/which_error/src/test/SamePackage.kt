package test.samepackage

import android.widget.ImageView
import coil3.load

fun f(view: ImageView, url: String) {
    view.load(url) { error("another file's") }
    view.load(url) { error(1) }
}
