package test

import android.widget.ImageView
import coil3.load
fun ImageView.display(block: () -> Unit) = block()
fun draw(view: ImageView) {
    view.load("url") { error("not a drawable") }
    view.display { error("unrelated lambda") }
    view.load("url") { error(123) }
}
