package test.overloads

import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest

class Both {
    fun take(number: Int, block: ImageRequest.Builder.() -> Unit) = Unit
    fun other(number: Int, block: () -> Unit) = Unit
    fun view(number: Int): ImageView = TODO()
    fun plain(number: Int): View = TODO()
    fun same(number: Int): ImageView = TODO()

    fun members() {
        take(1) { error("member") }
        take("a") { error("extension") }
        other(1) { error("member") }
        other("a") { error("extension") }
        topLevel(1) { error("member") }
        topLevel("a") { error("top level") }
        apart(1) { error("member") }
        apart("a") { error("top level") }
    }

    fun topLevel(number: Int, block: ImageRequest.Builder.() -> Unit) = Unit
    fun apart(number: Int, block: () -> Unit) = Unit
}

fun Both.take(text: String, block: () -> Unit) = Unit
fun Both.other(text: String, block: ImageRequest.Builder.() -> Unit) = Unit
fun Both.view(text: String): View = TODO()
fun Both.plain(text: String): ImageView = TODO()
fun Both.same(text: String): ImageView = TODO()
fun topLevel(text: String, block: () -> Unit) = Unit
fun apart(text: String, block: ImageRequest.Builder.() -> Unit) = Unit

fun on(block: ImageRequest.Builder.() -> Unit) = Unit
fun on(block: (String, Int) -> Unit) = Unit
fun on(target: Both) = Unit
fun typed(block: (ImageRequest.Builder) -> Unit) = Unit
fun typed(block: (String) -> Unit) = Unit
fun named(block: (ImageRequest.Builder) -> Unit) = Unit
fun named(other: () -> Unit) = Unit
fun mixed(number: Int, block: (ImageRequest.Builder) -> Unit) = Unit
fun mixed(text: String, block: () -> Unit) = Unit
fun mixed(text: String, both: Both) = Unit

class Builders : ArrayList<ImageRequest.Builder>()
class Box<T>(val value: T)
class BuilderBox : Comparable<ImageRequest.Builder> {
    override fun compareTo(other: ImageRequest.Builder) = 0
}

fun List<ImageRequest.Builder>.each(block: () -> Unit) = Unit
fun List<*>.any(block: () -> Unit) = Unit
fun Box<ImageRequest.Builder>.each(block: () -> Unit) = Unit
fun Box<out Any>.any(block: () -> Unit) = Unit
fun Comparable<ImageRequest.Builder>.each(block: () -> Unit) = Unit
fun <T> T.given(block: T.() -> Unit) = Unit
fun <T : ImageRequest.Builder> T.bound(block: () -> Unit) = Unit

typealias Configure = ImageRequest.Builder.() -> Unit
typealias Picture = ImageView

fun aliased(block: Configure) = Unit
fun picture(): Picture = TODO()

context(both: Both)
fun contextual(view: ImageView) {
    view.load("url") { error("context parameter") }
}

fun calls(both: Both, builders: Builders, box: Box<ImageRequest.Builder>, comparable: BuilderBox, builder: ImageRequest.Builder, any: Any) {
    both.take(1) { error("member") }
    both.take("a") { error("extension") }
    both.other(1) { error("member") }
    both.other("a") { error("extension") }
    both.view(1).load("url") { error("member's result") }
    both.plain("a").load("url") { error("extension's result") }
    both.same(1).load("url") { error("member's result") }
    both.same("a").load("url") { error("extension's result") }
    on { error("a builder") }
    on { a, b -> error("two parameters") }
    typed { b: String -> error("a String") }
    typed { b: ImageRequest.Builder -> error("a builder") }
    named(block = { error("a builder") })
    named(other = { error("nothing") })
    mixed(1) { error("a builder") }
    mixed("a") { error("nothing") }
    builders.each { error("declared receiver") }
    builders.any { error("neither") }
    box.each { error("both") }
    box.any { error("argument") }
    comparable.each { error("declared receiver") }
    builder.given { error("generic") }
    any.given { error("any") }
    builder.bound { error("bound") }
    aliased { error("type alias") }
    picture().load("url") { error("type alias") }
    builder.runCatching { error("stdlib") }.onFailure { error("a Result") }
    builder.takeUnless { error("stdlib") }
    sequenceOf(builder).map { error("sequence") }
    synchronized(builder) { error("not by an argument") }
    lazy<ImageRequest.Builder> { error("inferred result") }
    lazyOf(builder).let { error("Lazy") }
    kotlin.run<ImageRequest.Builder> { error("type argument") }
}
