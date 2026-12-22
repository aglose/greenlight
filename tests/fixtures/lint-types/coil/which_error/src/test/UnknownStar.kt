package test.unknownstar

import android.widget.ImageView
import coil3.load
import missing.library.*

fun f(view: ImageView, url: String) {
    view.load(url) { error("an unresolved star import") }
}
