package coil3.request

import android.widget.ImageView
import coil3.load

class InCoilsPackage(private val view: ImageView) {
    fun f() {
        view.load(1) { error(1) }
        view.load(1) { error("text") }
    }
}
