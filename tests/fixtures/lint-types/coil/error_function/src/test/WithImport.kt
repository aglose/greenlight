package test.withimport

import android.graphics.drawable.Drawable
import android.widget.ImageView
import coil3.Image
import coil3.load
import coil3.request.error

class Loads(private val imageView: ImageView) {
    fun loads(url: String, drawable: Drawable, none: Drawable?, image: Image, any: Any) {
        imageView.load(url) { error(1) }
        imageView.load(url) { error(drawable) }
        imageView.load(url) { error(none) }
        imageView.load(url) { error(image) }
        imageView.load(url) { error(null) }
        imageView.load(url) { error { image } }
        imageView.load(url) { error("message") }
        imageView.load(url) { error("message $url") }
        imageView.load(url) { error(any) }
        imageView.load(url) { error(1L) }
        imageView.load(url) { error(1.5) }
        imageView.load(url) { error(url.length) }
        imageView.load(url) { error(url.length.toString()) }
        imageView.load(url) { kotlin.error(3) }
        imageView.load(url) { listOf(1).forEach { error(it) } }
        imageView.load(url) { listOf("").forEach { error(it) } }
    }
}
