package test.scopes

import android.R
import android.view.View
import android.widget.ImageView
import coil3.Image
import coil3.load
import coil3.request.ImageRequest
import java.io.File
import java.io.Serializable

open class WithCompanion {
    companion object {
        fun error(message: String) = Unit
    }
}

open class InTheMiddle : WithCompanion()

class Sub(private val view: ImageView) : InTheMiddle() {
    fun f(url: String) {
        view.load(url) { error("a superclass's companion") }
        view.load(url) { error(1) }
    }
}

interface CompanionInterface {
    companion object {
        fun error(message: String) = Unit
    }
}

class Implementing(private val view: ImageView) : CompanionInterface {
    fun f(url: String) = view.load(url) { error("an interface's companion") }
}

object Holder {
    fun error(message: String) = Unit

    class Nested(private val view: ImageView) {
        fun f(url: String) = view.load(url) { error("the object around") }
    }
}

class InObjectLiteral(private val view: ImageView) {
    fun f(url: String) {
        object : InTheMiddle() {
            fun g() = view.load(url) { error("a superclass's companion") }
        }
        class Local : InTheMiddle() {
            fun g() = view.load(url) { error("a superclass's companion") }
        }
    }
}

enum class Kind {
    A;

    object error {
        operator fun invoke(message: String) = Unit
    }

    fun f(view: ImageView, url: String) = view.load(url) { error("an object called error") }
}

class Called(private val view: ImageView) {
    val error = Invoked()
    fun f(url: String) {
        view.load(url) { error("invoke") }
        view.load(url) { error(1) }
    }
}

class Invoked {
    operator fun invoke(message: String) = Unit
}

class CalledExtension(private val view: ImageView) {
    val error = File("")
    fun f(url: String) {
        view.load(url) { error("an extension invoke") }
        view.load(url) { error(1) }
    }
}

operator fun File.invoke(message: String) = Unit

class NullableError(private val view: ImageView, val error: String?) {
    fun f(url: String) {
        view.load(url) { error("the property is a String") }
        view.load(url) { error(error ?: "none") }
    }
}

class PrivateMember(private val view: ImageView) : Hiding() {
    fun f(url: String) {
        view.load(url) { error("private in the superclass") }
        view.load(url) { error(1) }
        view.load(url) { error(1.5) }
    }
}

open class Hiding {
    private fun error(message: String) = Unit
    protected fun error(number: Int) = Unit
    internal fun error(number: Double) = Unit
}

class Overloads(private val view: ImageView) {
    fun error(view: View) = Unit
    fun error(file: File, more: Int = 1) = Unit
    fun error(names: List<String>) = Unit
    fun error(serializable: Serializable) = Unit
    fun error(block: () -> Unit) = Unit
    fun error(vararg numbers: Long) = Unit
    fun error(flag: Boolean?) = Unit

    fun f(url: String, any: Any, image: Image, sequence: CharSequence, array: Array<String>, map: Map<String, String>, mutable: MutableList<String>, function: () -> Unit, number: Long, short: Short) {
        view.load(url) { error(view) }
        view.load(url) { error(any) }
        view.load(url) { error(sequence) }
        view.load(url) { error("serializable") }
        view.load(url) { error(StringBuilder("serializable")) }
        view.load(url) { error(array) }
        view.load(url) { error(map) }
        view.load(url) { error(mutable) }
        view.load(url) { error(function) }
        view.load(url) { error { } }
        view.load(url) { error(number) }
        view.load(url) { error(short) }
        view.load(url) { error(1 + 2) }
        view.load(url) { error(true) }
        view.load(url) { error(Thread()) }
        view.load(url) { error(object : Thread() {}) }
        view.load(url) { error(object : View(null) {}) }
        view.load(url) { error(Kind.A) }
        view.load(url) { error(Holder) }
        view.load(url) { error(String::class) }
        view.load(url) { error(url::length) }
        view.load(url) { error('c') }
        view.load(url) { error(1..2) }
    }
}

class Casts(private val view: ImageView) {
    fun f(url: String, any: Any, maybe: Any?, text: String?, platform: File) {
        if (any is Image) view.load(url) { error(any) }
        if (any is String) view.load(url) { error(any) }
        view.load(url) { if (any is Image) error(any) else error(any) }
        view.load(url) { if (maybe != null) error(maybe) }
        view.load(url) { if (text != null) error(text) }
        view.load(url) { error(text!!) }
        view.load(url) { error(text ?: "none") }
        view.load(url) { error(text.orEmpty()) }
        view.load(url) { text?.let { error(it) } }
        view.load(url) { error(platform.parentFile) }
        view.load(url) { error(platform.name) }
        view.load(url) { error(any as Image) }
        view.load(url) { error(any as String) }
        view.load(url) { error((any as? Image) ?: "none") }
        view.load(url) { error(if (url.isEmpty()) "a" else "b") }
        view.load(url) { error(when { url.isEmpty() -> "a"; else -> "b" }) }
        view.load(url) { error("a" + 1) }
        view.load(url) { error(url.trim().length + 1) }
        view.load(url) { error(url[0]) }
        view.load(url) { error("%s".format(url)) }
        view.load(url) { error(error("argument")) }
        view.load(url) { error(TODO()) }
        view.load(url) { error(throw Exception()) }
        view.load(url) { error(lazy { "x" }.value) }
        view.load(url) { error(this) }
        view.load(url) { error(this@Casts) }
        view.load(url) { error(R.drawable.ic_delete) }
        view.load(url) { error(android.R.drawable.ic_delete) }
        view.load(url) { error(-1) }
        view.load(url) { error(+1) }
        view.load(url) { error(1L) }
        view.load(url) { error(1u) }
        view.load(url) { error(*arrayOf(1)) }
        view.load(url) { error() }
        view.load(url) { error("a", "b") }
        view.load(url) { error("a") { } }
        view.load(url) { (error("parentheses")) }
        view.load(url) { `error`("backticks") }
        view.load(url) { error<String>("type argument") }
    }

    fun <T> generic(url: String, value: T, bounded: List<T>) where T : Any {
        view.load(url) { error(value) }
        view.load(url) { error(bounded) }
        view.load(url) { error(bounded.first()) }
    }

    fun outsideOfTheBuilder(url: String, loader: ImageViewLoader, any: Any) {
        loader.load { error(1) }
        loader.load { error { "a lambda" } }
        loader.load { error({ "a lambda" }) }
        loader.load { error(null) }
        loader.load { error(error("argument")) }
        loader.load { error(any) }
        loader.load { error(any as Image) }
        loader.load { error(notDeclared) }
        loader.load { error(url::length) }
    }
}

class ImageViewLoader {
    fun load(block: () -> Unit) = Unit
}

class DeepReceivers(private val view: ImageView) {
    fun f(url: String, builder: ImageRequest.Builder) {
        view.load(url) { with(Overloads(view)) { error("serializable") } }
        view.load(url) { with(StringBuilder()) { error("text") } }
        view.load(url) { buildString { error("text") } }
        view.load(url) { buildList<Image> { error(first()) } }
        view.load(url) { buildList<String> { error(first()) } }
        view.load(url) { Thread { error("thread") }.start() }
        view.load(url) { view.post { error("post") } }
        view.load(url) { sequence<Int> { error("sequence") } }
        with(StringBuilder()) { view.load(url) { error("text") } }
        with(builder) { view.load(url) { error("text") } }
        builder.listener(object : ImageRequest.Listener {
            override fun onStart(request: ImageRequest) {
                error("not in a lambda")
                view.load(url) { error("a listener has none") }
            }
        })
    }
}
