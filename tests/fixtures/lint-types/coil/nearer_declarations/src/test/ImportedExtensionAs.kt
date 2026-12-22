package test.importedextensionas

import android.widget.ImageView
import coil3.load as into
import coil3.request.error as image
import others.failing as error

fun f(view: ImageView) {
    view.into(1) { error("another extension") }
    view.into(1) { error(1) }
    view.into(1) { image(1) }
}
