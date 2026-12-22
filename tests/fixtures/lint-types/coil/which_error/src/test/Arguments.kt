package test.arguments

import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.Drawable
import android.widget.ImageView
import coil3.Image
import coil3.load
import java.util.concurrent.Callable

class Both {
    fun value(number: Int): String = ""
    fun text(number: Int): Image = TODO()
    val image: Image = TODO()
    fun nothing(): Nothing = TODO()
    operator fun get(number: Int): String = ""
    operator fun plus(number: Int): String = ""
}

fun Both.value(text: String): Image = TODO()
fun Both.text(text: String): String = ""

fun value(text: String): Image = TODO()
fun number(text: String): Int = 1
fun image(text: String): Image = TODO()
fun <T> same(value: T): T = value

class Holder(private val view: ImageView) {
    fun value(number: Int): String = ""
    fun number(number: Int): Image = TODO()
    fun drawable(): Drawable = TODO()
    fun maybe(): Drawable? = null

    fun f(both: Both, any: Any, drawable: Drawable) {
        view.load(1) { error(both.value(1)) }
        view.load(1) { error(both.value("a")) }
        view.load(1) { error(both.text(1)) }
        view.load(1) { error(both.text("a")) }
        view.load(1) { error(both.image) }
        view.load(1) { error(both.nothing()) }
        view.load(1) { error(value(1)) }
        view.load(1) { error(value("a")) }
        view.load(1) { error(number(1)) }
        view.load(1) { error(number("a")) }
        view.load(1) { error(image("a")) }
        view.load(1) { error(same(1)) }
        view.load(1) { error(same(both.image)) }
        view.load(1) { error(drawable) }
        view.load(1) { error(drawable()) }
        view.load(1) { error(maybe()!!) }
        view.load(1) { error(maybe() ?: ColorDrawable(1)) }
        view.load(1) { error(maybe() ?: both.image) }
        view.load(1) { error(if (any is Image) any else both.image) }
        view.load(1) { error(run { both.image }) }
        view.load(1) { error(run { "text" }) }
        view.load(1) { error(both.run { image }) }
        view.load(1) { error(Callable { 1 }) }
        view.load(1) { error(return@load) }
        view.load(1) { error(both.value(1) as Any) }
        view.load(1) { error((both.value(1) as Any) as Image) }
        view.load(1) { error("a".also { }) }
        view.load(1) { error(view.context.getString(1)) }
        view.load(1) { error(view.context.getDrawable(1)!!) }
        view.load(1) { error(view.resources) }
        view.load(1) { error(1 to 2) }
        view.load(1) { error(1 shl 2) }
        view.load(1) { error(arrayOf(1)) }
        view.load(1) { error(intArrayOf(1)) }
        view.load(1) { error(Int.MAX_VALUE) }
        view.load(1) { error(Unit) }
        view.load(1) { error(true) }
        view.load(1) { error(1.0f) }
    }
}

open class Takes {
    fun error(cloneable: java.lang.Cloneable) = Unit
    fun error(iterable: java.lang.Iterable<String>) = Unit
    fun error(number: java.lang.Number) = Unit
    fun error(box: java.lang.Integer) = Unit
    fun error(any: java.lang.Comparable<String>) = Unit
}

class Mapped(private val view: ImageView) : Takes() {
    fun f(array: Array<String>, ints: IntArray, list: List<String>, java: java.util.ArrayList<String>, drawable: Drawable) {
        view.load(1) { error(array) }
        view.load(1) { error(ints) }
        view.load(1) { error(list) }
        view.load(1) { error(java) }
        view.load(1) { error(1) }
        view.load(1) { error(1.5) }
        view.load(1) { error("text") }
        view.load(1) { error(drawable) }
        view.load(1) { error(Kind.A) }
    }
}

enum class Kind { A }

class TakesConstable(private val view: ImageView) {
    fun error(constable: java.lang.constant.Constable) = Unit
    fun f(drawable: Drawable) {
        view.load(1) { error(1) }
        view.load(1) { error("text") }
        view.load(1) { error(Kind.A) }
        view.load(1) { error(drawable) }
    }
}

class Locals(private val view: ImageView) {
    fun f(both: Both) {
        val value = both.value("a")
        view.load(1) { error(value) }
        val text = both.text("a")
        view.load(1) { error(text) }
        var again = both.value("a")
        view.load(1) { error(again) }
        both.value("a").let { view.load(1) { error(it) } }
        both.value("a").let { image -> view.load(1) { error(image) } }
        both.text("a").let { view.load(1) { error(it) } }
        both.value("a").run { view.load(1) { error(this) } }
        view.load(1) { both.value("a").run { error(this) } }
        view.load(1) { both.value("a").apply { error("text") } }
        listOf(both.value("a")).forEach { view.load(1) { error(it) } }
        view.load(1) { error(both["a"]) }
        view.load(1) { error(both[1]) }
        view.load(1) { error(both + "a") }
        view.load(1) { error(-both) }
    }
}

operator fun Both.get(text: String): Image = TODO()
operator fun Both.plus(text: String): Image = TODO()
operator fun Both.unaryMinus(): Image = TODO()
