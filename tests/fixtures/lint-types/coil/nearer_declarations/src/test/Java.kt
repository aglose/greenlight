package test.java

import android.view.LayoutInflater
import android.widget.ImageView
import coil3.load
import java.util.logging.Logger

class Extending(private val view: ImageView) : Legacy() {
    fun f() = view.load(1) { error("a superclass in Java") }
}

class Handed(private val view: ImageView) {
    fun f(legacy: Legacy) {
        legacy.run { view.load(1) { error("a receiver in Java") } }
        view.load(1) { error(legacy.text()) }
        legacy.view().load(1) { error("a view from Java") }
        with(Logger.getGlobal()) { view.load(1) { error("a logger") } }
    }
}
