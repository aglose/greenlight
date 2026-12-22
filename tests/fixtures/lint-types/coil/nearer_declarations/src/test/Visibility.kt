package test.visibility

import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest

class Hidden(private val view: ImageView) {
    @Deprecated("no", level = DeprecationLevel.HIDDEN)
    fun error(message: String) = Unit
    fun f() = view.load(1) { error("hidden") }
}

class HiddenError(private val view: ImageView) {
    @Deprecated("no", level = DeprecationLevel.ERROR)
    fun error(message: String) = Unit
    fun f() = view.load(1) { error("an error") }
}

class HiddenLoad(private val view: ImageView) {
    @Deprecated("no", level = DeprecationLevel.HIDDEN)
    fun configure(block: ImageRequest.Builder.() -> Unit) = Unit
    fun f() = configure { error("the hidden one takes a builder") }
}

fun configure(block: () -> Unit) = Unit

class PrivateLoad(private val view: ImageView) : WithPrivate() {
    fun f() = prepare { error("the private one takes a builder") }
}

open class WithPrivate {
    private fun prepare(block: ImageRequest.Builder.() -> Unit) = Unit
}

fun prepare(block: () -> Unit) = Unit

class PrivateReceiver(private val view: ImageView) {
    fun f(other: WithPrivate) = other.prepare { error("the private one takes a builder") }
}

fun WithPrivate.prepare(block: () -> Unit) = Unit

@DslMarker
annotation class Dsl

@Dsl
class Outer {
    fun error(message: String) = Unit
}

@Dsl
class Middle {
    fun nothing() = Unit
}

fun outer(block: Outer.() -> Unit) = Unit
fun middle(block: Middle.() -> Unit) = Unit

fun dsl(view: ImageView) {
    outer { view.load(1) { error("not marked in between") } }
    outer { middle { view.load(1) { error("hidden by the marker") } } }
    view.load(1) { outer { middle { error("hidden by the marker") } } }
    middle { view.load(1) { error("the marked one has none") } }
}

context(own: Outer)
fun contextual(view: ImageView) = view.load(1) { error("a context parameter is no receiver") }

context(builder: ImageRequest.Builder)
fun inContext(block: () -> Unit) = Unit

fun callsInContext(builder: ImageRequest.Builder) {
    with(builder) { inContext { error("the context is a builder") } }
}

class ContextualError(private val view: ImageView) {
    context(own: Outer)
    fun error(message: String) = Unit
    fun f() = view.load(1) { error("the context is missing") }
    context(own: Outer)
    fun g() = view.load(1) { error("the context is there") }
}

class InfixError(private val view: ImageView) {
    infix fun ImageRequest.Builder.error(message: String) = Unit
    fun f() = view.load(1) { error("infix") }
    fun g() = view.load(1) { this error "infix" }
}

class SuspendError(private val view: ImageView) {
    suspend fun error(message: String) = Unit
    fun f() = view.load(1) { error("suspend") }
}
