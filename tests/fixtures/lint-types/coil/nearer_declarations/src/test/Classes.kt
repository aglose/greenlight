package test.classes

import android.view.View
import android.widget.ImageView
import coil3.Image
import coil3.load
import coil3.request.ImageRequest

class NestedClass(private val view: ImageView) {
    fun f() = view.load(1) { error("a nested class") }
    fun g() = view.load(1) { error(1) }
    class error(message: String)
}

open class HasNested {
    class error(message: String)
}

class InheritsNested(private val view: ImageView) : HasNested() {
    fun f() = view.load(1) { error("an inherited nested class") }
}

class InnerClass(private val view: ImageView) {
    fun f() = view.load(1) { error("an inner class") }
    inner class error(message: String)
}

class InCompanion(private val view: ImageView) {
    fun f() = view.load(1) { error("a class of the companion") }
    companion object {
        class error(message: String)
    }
}

class SamInterface(private val view: ImageView) {
    fun f() = view.load(1) { error { "a constructor of a functional interface" } }
    fun g() = view.load(1) { error("text") }
    fun interface error {
        fun text(): String
    }
}

enum class Entry {
    error;

    operator fun invoke(message: String) = Unit
    fun f(view: ImageView) = view.load(1) { error("an entry") }
}

class LocalClass(private val view: ImageView) {
    fun f() {
        class error(message: String)
        view.load(1) { error("a local class") }
    }
}

// Values with a function type, or a type that has one.
class OfFunctionType : (ImageRequest) -> Image? {
    override fun invoke(request: ImageRequest): Image? = null
}

class OfRunnable : () -> Unit {
    override fun invoke() = Unit
}

class TakesRunnable(private val view: ImageView) {
    fun error(runnable: Runnable) = Unit
    fun f(block: () -> Unit, suspending: suspend () -> Unit, own: OfRunnable, any: Any) {
        view.load(1) { error(own) }
        view.load(1) { error(OfRunnable()) }
        view.load(1) { error(block) }
        view.load(1) { error(suspending) }
        view.load(1) { error { } }
        view.load(1) { error(::g) }
        view.load(1) { error(fun() {}) }
        if (any is Function0<*>) view.load(1) { error(any) }
        if (any is Runnable) view.load(1) { error(any) }
        view.load(1) { error(any) }
    }
    fun g() = Unit
}

class TakesFunction(private val view: ImageView) {
    fun f(own: OfFunctionType, block: (ImageRequest) -> Image?, other: (String) -> String) {
        view.load(1) { error(own) }
        view.load(1) { error(OfFunctionType()) }
        view.load(1) { error(block) }
        view.load(1) { error(other) }
        view.load(1) { error(OfRunnable()) }
        view.load(1) { error(TakesFunction::g) }
    }
    fun g() = Unit
}

class TakesOwnFunctional(private val view: ImageView) {
    fun interface Text {
        fun text(): String
    }
    fun error(text: Text) = Unit
    fun f(block: () -> String, own: OfText) {
        view.load(1) { error(block) }
        view.load(1) { error(own) }
        view.load(1) { error { "text" } }
        view.load(1) { error("text") }
    }
    class OfText : () -> String {
        override fun invoke() = ""
    }
}

class SuspendParameter(private val view: ImageView) {
    fun error(block: suspend () -> Unit) = Unit
    fun f(block: () -> Unit, own: OfRunnable) {
        view.load(1) { error(block) }
        view.load(1) { error(own) }
        view.load(1) { error("text") }
    }
}

typealias Message = String
typealias MessageOf<T> = List<T>

class Aliased(private val view: ImageView) {
    fun error(message: Message) = Unit
    fun error(messages: MessageOf<String>) = Unit
    fun f(list: ArrayList<String>, numbers: List<Int>) {
        view.load(1) { error("an alias") }
        view.load(1) { error(list) }
        view.load(1) { error(listOf("a")) }
        view.load(1) { error(numbers) }
        view.load(1) { error(1) }
    }
}

@JvmInline
value class Wrapped(val text: String)

open class GenericBase<T> {
    open fun error(value: T) = Unit
}

class OfString(private val view: ImageView) : GenericBase<String>() {
    fun f() {
        view.load(1) { error("the type argument") }
        view.load(1) { error(1) }
        view.load(1) { error(Wrapped("a")) }
    }
}

class OfOpen<T>(private val view: ImageView) : GenericBase<T>() {
    fun f(value: T) {
        view.load(1) { error("not the type argument") }
        view.load(1) { error(value) }
    }
}

class OfWrapped(private val view: ImageView) : GenericBase<Wrapped>() {
    fun f() {
        view.load(1) { error("a String") }
        view.load(1) { error(Wrapped("a")) }
    }
}

class Delegating(private val view: ImageView, map: Map<String, Any>) {
    val error: (String) -> Unit by map
    val inferred by lazy { "text" }
    val function by lazy { { text: String -> Unit } }
    fun f() {
        view.load(1) { error("a delegated property") }
        view.load(1) { error(inferred) }
    }
}

class DelegatedValue(private val view: ImageView) {
    val error by lazy { { text: String -> Unit } }
    fun f() {
        view.load(1) { error("a delegated property of an inferred type") }
        view.load(1) { error(1) }
    }
}

class GetterValue(private val view: ImageView) {
    val error get() = { text: String -> Unit }
    fun f() = view.load(1) { error("a getter of an inferred type") }
}

class ValueFromCall(private val view: ImageView) {
    val error = make()
    private fun make() = { text: String -> Unit }
    fun f() = view.load(1) { error("a property of an inferred type") }
}

class Receiving(private val view: ImageView) {
    val error: ImageRequest.Builder.(String) -> Unit = {}
    fun f() {
        view.load(1) { error("a function with a receiver") }
        view.load(1) { error(1) }
    }
}

class ReceivingOther(private val view: ImageView) {
    val error: View.(String) -> Unit = {}
    fun f() {
        view.load(1) { error("a function with another receiver") }
        view.load(1) { error(view, "both") }
    }
}

class ExtensionProperty(private val view: ImageView) {
    val ImageRequest.Builder.error: (String) -> Unit get() = {}
    fun f() = view.load(1) { error("an extension property") }
}
