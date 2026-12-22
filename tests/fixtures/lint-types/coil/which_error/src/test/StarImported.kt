package test.starimported

import android.widget.ImageView
import coil3.load
import test.samepackage.*

fun g(view: ImageView, url: String) {
    view.load(url) { error("star imported") }
    view.load(url) { error(1) }
}
