package test.other

import android.widget.ImageView
import coil3.load
import test.app.R as Res

class Aliased(private val view: ImageView) {
    fun show(url: String?) {
        view.load(url) { error(Res.drawable.broken) }
    }
}

class Shadowed(private val view: ImageView) {
    fun show(url: String?) {
        view.load(url) { error(R.drawable.broken) }
    }

    object R {
        object drawable {
            val broken: coil3.Image? = null
        }
    }
}
