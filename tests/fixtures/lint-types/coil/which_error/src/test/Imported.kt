package test.imported

import android.widget.ImageView
import coil3.load
import test.samepackage.error

fun f(view: ImageView, url: String) {
    view.load(url) { error("imported") }
    view.load(url) { error(1) }
}
