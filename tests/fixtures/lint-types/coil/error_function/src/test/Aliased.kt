package test.aliased

import android.widget.ImageView
import coil3.load as into
import coil3.request.ImageRequest as Request
import coil3.request.error as coilError
import kotlin.error as fail

typealias Req = Request.Builder

fun configure(block: Req.() -> Unit) = Unit

class Loads(private val imageView: ImageView) {
    fun loads(url: String) {
        imageView.into(url) { fail("message") }
        imageView.into(url) { error("message") }
        imageView.into(url) { coilError(1) }
        Request.Builder(imageView.context).apply { fail("message") }
        configure { fail("message") }
        configure { kotlin.error("message") }
    }
}
