package test.stdlibas

import android.widget.ImageView
import coil3.load
import kotlin.error as fail

fun fail(message: String) = Unit

class Own(private val view: ImageView) {
    fun f() {
        view.load(1) { fail("text") }
        view.load(1) { fail(1) }
        view.load(1) { error(1) }
    }
}

class Declares(private val view: ImageView) {
    fun fail(message: String) = Unit
    fun f() {
        view.load(1) { fail("text") }
        view.load(1) { fail(1) }
    }
}
