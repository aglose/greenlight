package test.members

import android.app.Activity
import android.content.Context
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
import org.xml.sax.ErrorHandler
import org.xml.sax.SAXParseException
import org.xml.sax.helpers.DefaultHandler

private val url = "https://example.com"

// A member of an enclosing class, with the argument's type and with another.
class Own(private val view: ImageView) {
    fun error(message: String) = Unit

    fun f() {
        view.load(url) { error("mine") }
        view.load(url) { error(1) }
        view.load(url) { error(message = "mine") }
        view.load(url) { error(StringBuilder()) }
        view.load(url) { listOf(1).forEach { error("mine") } }
    }
}

class Private(private val view: ImageView) {
    private fun error(message: Any): Nothing = throw IllegalStateException()
    fun f() = view.load(url) { error("mine") }
}

class Arguments(private val view: ImageView) {
    fun error(message: String, cause: Throwable) = Unit
    fun error() = Unit
    fun f() {
        view.load(url) { error("one argument") }
        view.load(url) { error() }
        view.load(url) { error("two", Exception()) }
    }
}

class Defaults(private val view: ImageView) {
    fun error(message: String, cause: Throwable? = null) = Unit
    fun f() = view.load(url) { error("mine") }
}

class Varargs(private val view: ImageView) {
    fun error(vararg messages: String) = Unit
    fun f() {
        view.load(url) { error("mine") }
        view.load(url) { error(1) }
    }
}

class Generic(private val view: ImageView) {
    fun <T : Number> error(value: T) = Unit
    fun f() {
        view.load(url) { error(1) }
        view.load(url) { error("not a number") }
    }
}

open class Parent {
    open fun error(message: String) = Unit
    private fun error(number: Int) = Unit
}

open class ChildOfParent : Parent()

class Child(private val view: ImageView) : ChildOfParent() {
    fun f() {
        view.load(url) { error("inherited") }
        view.load(url) { error(1) }
    }
}

// Java's: org.xml.sax.ErrorHandler.error(SAXParseException).
class Handler(private val view: ImageView) : DefaultHandler() {
    fun f(e: SAXParseException) {
        view.load(url) { error("not an exception") }
        view.load(url) { error(e) }
        view.load(url) { error(null) }
    }
}

class Screen : Activity() {
    fun f() = ImageView(this).load(url) { error("an activity has none") }
}

class Property(private val view: ImageView) {
    val error: (String) -> Unit = {}
    fun f() {
        view.load(url) { error("a property") }
        view.load(url) { error(1) }
    }
}

class NotCallable(private val view: ImageView) {
    val error: String = ""
    var other = 1
    fun f() {
        view.load(url) { error("the property is a String") }
        view.load(url) { error(error) }
    }
}

class Inner(private val view: ImageView) {
    fun error(message: String) = Unit

    inner class Nested {
        fun f() = view.load(url) { error("the outer class's") }
    }

    class Static(private val view: ImageView) {
        fun f() = view.load(url) { error("not the outer class's") }
    }
}

class Companion(private val view: ImageView) {
    fun f() = view.load(url) { error("the companion's") }

    companion object {
        fun error(message: String) = Unit
    }
}

class OwnExtension(private val view: ImageView) {
    fun ImageRequest.Builder.error(message: String) = Unit
    fun f() {
        view.load(url) { error("an extension of the class") }
        view.load(url) { error(1) }
    }
}

class StringExtension(private val view: ImageView) {
    fun String.error(message: String) = Unit
    fun f() = view.load(url) { error("an extension of String") }
}

class Scoped(private val view: ImageView) {
    fun f(own: Own, other: String) {
        with(own) { view.load(url) { error("an implicit receiver's") } }
        view.load(url) { with(own) { error("an implicit receiver's") } }
        view.load(url) { with(other) { error("String has none") } }
        view.load(url) { own.error("a receiver") }
        view.load(url) { other.apply { error("String has none") } }
    }
}

class Handling(private val view: ImageView) {
    val handler = object : ErrorHandler {
        override fun warning(e: SAXParseException) = Unit
        override fun fatalError(e: SAXParseException) = Unit
        override fun error(e: SAXParseException) {
            view.load(url) { error("not an exception") }
            view.load(url) { error(e) }
        }
    }
    val own = object {
        fun error(message: String) = Unit
        fun f() = view.load(url) { error("the object's") }
    }
}

fun Context.locals(view: ImageView, error: (Int) -> Unit) {
    view.load(url) { error(1) }
    view.load(url) { error("not a number") }
}

fun Context.local(view: ImageView) {
    fun error(message: String) = Unit
    view.load(url) { error("local") }
    view.load(url) { error(1) }
}

fun Context.later(view: ImageView) {
    view.load(url) { error("before the local function") }
    fun error(message: String) = Unit
}

fun Context.inside(view: ImageView) {
    view.load(url) {
        fun error(message: String) = Unit
        error("local")
    }
    view.load(url) { error -> error("the lambda's parameter") }
    view.load(url) { listOf("").forEach { error -> error(error) } }
    view.load(url) { try { size(1) } catch (error: Exception) { error("caught") } }
    view.load(url) {
        val error = 1
        error("a local variable that is no function")
    }
}
