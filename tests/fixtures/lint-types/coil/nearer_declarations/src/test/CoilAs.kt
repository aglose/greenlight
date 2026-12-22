package test.coilas

import android.widget.ImageView
import coil3.load as into
import coil3.request.error as image

fun f(view: ImageView) {
    view.into(1) { error("text") }
    view.into(1) { error(1) }
    view.into(1) { image(1) }
    view.into(1) { this.error("text") }
    view.into(1) { this.image(1) }
}
