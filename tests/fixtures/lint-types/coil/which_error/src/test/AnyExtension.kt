package test.anyextension

import android.widget.ImageView
import coil3.load

fun Any.error(text: CharSequence) = Unit
fun <T : Number> T.error(number: Double) = Unit

class AnyExtension(private val view: ImageView) {
    fun f() {
        view.load(1) { error("text") }
        view.load(1) { error(1) }
        view.load(1) { error(1.5) }
        view.load(1) { 1.apply { error(1.5) } }
    }
}

val String.error: (Boolean) -> Unit get() = {}

fun String.property(view: ImageView) {
    view.load(1) { error(true) }
    view.load(1) { error(1) }
}
