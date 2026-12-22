package test.importedextension

import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest

fun ImageRequest.Builder.error(message: String) = Unit
fun String.error(number: Int) = Unit

fun f(view: ImageView, url: String) {
    view.load(url) { error("an extension") }
    view.load(url) { error(1) }
    view.load(url) { url.error(1) }
    view.load(url) { url.apply { error(1) } }
}
