package test.importedentries

import android.widget.ImageView
import coil3.load
import others.Level.*

fun f(view: ImageView) {
    view.load(1) { error("an entry that is called") }
}
