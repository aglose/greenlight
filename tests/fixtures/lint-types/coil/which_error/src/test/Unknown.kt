package test.unknown

import android.widget.ImageView
import coil3.load
import missing.library.Something

open class Base : Something()

class Unresolved(private val view: ImageView, private val something: Something) : Base() {
    fun f(url: String) {
        view.load(url) { error("an unresolved superclass") }
        view.load(url) { error(something) }
        view.load(url) { error(notDeclared) }
        view.load(url) { something.apply { error("an unresolved receiver") } }
    }
}

class Resolved(private val view: ImageView, private val something: Something) {
    fun f(url: String) {
        view.load(url) { error(something) }
        view.load(url) { error(notDeclared) }
        view.load(url) { error(something.name) }
        view.load(url) { something.apply { error("an unresolved receiver") } }
        view.load(url) { something.use { error("an unresolved call") } }
        view.load(url) { notDeclared { error("an unresolved call") } }
        something.image.load(url) { error("an unresolved receiver") }
        notDeclared.apply { error("an unresolved receiver") }
    }
}
