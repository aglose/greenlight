package test.importedmember

import android.widget.ImageView
import coil3.load
import others.Reporter.error

fun f(view: ImageView) {
    view.load(1) { error("an object's function") }
    view.load(1) { error(1) }
}
