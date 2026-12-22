package test.importedquiet

import android.widget.ImageView
import coil3.load
import others.Quiet.error

fun f(view: ImageView) {
    view.load(1) { error("an entry that is not") }
    view.load(1) { error(error) }
}
