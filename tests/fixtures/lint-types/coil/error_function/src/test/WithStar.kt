package test.star

import android.graphics.drawable.Drawable
import android.widget.ImageView
import coil3.*
import coil3.request.*

class Loads(private val imageView: ImageView) {
    fun loads(url: String, drawable: Drawable, any: Any) {
        imageView.load(url) { error(1) }
        imageView.load(url) { error(drawable) }
        imageView.load(url) { error("message") }
        imageView.load(url) { error(any) }
        val request = ImageRequest.Builder(imageView.context).data(url).apply { error("message") }.build()
    }
}
