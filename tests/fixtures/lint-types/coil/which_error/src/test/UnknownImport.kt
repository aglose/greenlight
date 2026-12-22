package test.unknownimport

import android.widget.ImageView
import coil3.load
import missing.library.error

fun f(view: ImageView, url: String) {
    view.load(url) { error("an unresolved import") }
    view.load(url) { kotlin.error("qualified") }
}
