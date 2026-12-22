package test.importedas

import android.widget.ImageView
import coil3.load
import others.log as error

fun f(view: ImageView) {
    view.load(1) { error("another function") }
    view.load(1) { error(1) }
}
