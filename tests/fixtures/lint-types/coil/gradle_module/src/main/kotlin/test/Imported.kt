package test.other

import android.widget.ImageView
import coil3.load
import coil3.request.error
import test.app.R

class Imported(private val view: ImageView) {
    fun show(url: String?) {
        view.load(url) { error(R.drawable.broken) }
        view.load(url) { error("message") }
    }
}
