package test.contextual

import android.widget.ImageView
import coil3.load
import test.ctx.Logger

context(l: Logger) fun error(message: String) = Unit

fun useContext(view: ImageView, logger: Logger, lam: context(Logger) () -> Unit) {
    view.load(1) { error("contextual function, no context") }
    with(logger) { view.load(1) { error("with") } }
}
