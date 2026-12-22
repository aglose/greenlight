package test.receivers

import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest

interface TakesText {
    fun error(text: String) = Unit
}

interface TakesNumber {
    fun error(number: Int) = Unit
}

open class Base(val view: ImageView) {
    fun f(any: Any) {
        view.load(1) { error("text") }
        if (this is TakesText) view.load(1) { error("text") }
        if (this !is TakesText) return
        view.load(1) { error("text") }
        view.load(1) { error(1) }
    }

    fun g(any: Any) {
        this as TakesNumber
        view.load(1) { error(1) }
    }

    fun h(any: Any) {
        view.load(1) { if (this@Base is TakesText) error("text") }
        with(any) { if (this is TakesText) view.load(1) { error("text") } }
        any.apply { if (this@Base is TakesText) view.load(1) { error("text") } }
    }

    fun i() {
        view.load(1) { error("text") }
        view.load(1) { this as Any; error("text") }
    }
}

class ByDelegation(private val view: ImageView, text: TakesText) : TakesText by text {
    fun f() {
        view.load(1) { error("text") }
        view.load(1) { error(1) }
    }
}

class OfParameter<T : TakesText, N>(private val text: T, private val any: N, private val view: ImageView) {
    fun f() {
        text.run { view.load(1) { error("text") } }
        text.run { view.load(1) { error(1) } }
        any.run { view.load(1) { error("text") } }
        with(text) { view.load(1) { error("text") } }
    }
}

fun <T : TakesText> T.extension(view: ImageView) = view.load(1) { error("text") }
fun <T : TakesText> T.other(view: ImageView) = view.load(1) { error(1) }
fun <T> T.unbound(view: ImageView) = view.load(1) { error("text") }
fun <T> T.both(view: ImageView) where T : TakesText, T : TakesNumber = view.load(1) { error(1) }

// An extension on what is around, not on the builder.
fun View.error(text: String) = Unit

class Extended(context: Context) : ImageView(context) {
    fun f() {
        load(1) { error("text") }
        load(1) { error(1) }
        this.load(1) { error("text") }
    }
}

class NotExtended(private val view: ImageView) {
    fun f() {
        view.load(1) { error("text") }
        view.load(1) { with(view) { error("text") } }
        view.apply { load(1) { error("text") } }
    }
}

fun functions(view: ImageView, text: TakesText, nullable: TakesText?) {
    view.load(1, builder = fun ImageRequest.Builder.() { error("text") })
    view.load(1) { val f = fun TakesText.() { error("text") } }
    view.load(1) { val f: TakesText.() -> Unit = { error("text") } }
    view.load(1) { val f: TakesNumber.() -> Unit = { error("text") } }
    view.load(1) { with(nullable) { error("text") } }
    view.load(1) { nullable?.apply { error("text") } }
    view.load(1) { text.apply { error("text") } }
    view.load(1) { text.let { error("text") } }
    view.load(1) { object : TakesText { init { error("text") } } }
    view.load(1) { object : TakesNumber { init { error("text") } } }
}
