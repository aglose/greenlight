package test.scoping

import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
import others.Reporter
import others.Tool
import others.build
import others.configure
import others.convert
import others.tool

class NamedKotlin(private val view: ImageView) {
    val kotlin = Reporter
    fun f() {
        view.load(1) { kotlin.error("a property called kotlin") }
        view.load(1) { this@NamedKotlin.kotlin.error("a property called kotlin") }
        view.load(1) { val kotlin = Reporter; kotlin.error("a local called kotlin") }
    }
}

class NestedKotlin(private val view: ImageView) {
    object kotlin {
        fun error(message: String) = Unit
    }
    fun f() = view.load(1) { kotlin.error("an object called kotlin") }
}

fun scoping(view: ImageView, tool: Tool, builder: ImageRequest.Builder, maybe: Tool?, text: String) {
    view.load(1) { kotlin.error("the package") }
    tool.configure { view.load(1) { error("the tool's") } }
    tool.convert { view.load(1) { error("not the tool's") } }
    build(tool) { view.load(1) { error("the tool's") } }
    build(builder) { error("a builder") }
    build(text) { view.load(1) { error("a String has none") } }
    builder.configure { error("a builder") }
    builder.convert { error("a builder") }
    tool { view.load(1) { error("the tool's") } }
    tool("name") { view.load(1) { error("a parameter") } }
    tool { fine(); builder.apply { error("the tool's") } }
    maybe?.run { view.load(1) { error("the tool's") } }
    maybe.run { view.load(1) { error("a nullable receiver") } }
    maybe.run { if (this != null) view.load(1) { error("not null any more") } }
    maybe.run { this!!; view.load(1) { error("not null any more") } }
    maybe.run { this ?: return; view.load(1) { error("not null any more") } }
    listOf(tool).forEach { it.run { view.load(1) { error("the tool's") } } }
    listOf(tool).first().run { view.load(1) { error("the tool's") } }
    listOf(tool).map { it.toString() }.first().run { view.load(1) { error("a String has none") } }
    mapOf(1 to tool)[1]?.run { view.load(1) { error("the tool's") } }
    (if (text.isEmpty()) tool else null)?.run { view.load(1) { error("the tool's") } }
    (if (text.isEmpty()) tool else text).run { view.load(1) { error("neither") } }
    runCatching { view.load(1) { error("caught") } }
    tool.runCatching { view.load(1) { error("the tool's") } }
    buildMap<String, String> { view.load(1) { error("a map has none") } }
    val block: Tool.() -> Unit = { view.load(1) { error("the tool's") } }
    val inferred = fun Tool.() { view.load(1) { error("the tool's") } }
    fun Tool.local() = view.load(1) { error("the tool's") }
    Tool().apply { fine() }.apply { view.load(1) { error("the tool's") } }
    val made = Tool().also { it.fine() }
    made.run { view.load(1) { error("the tool's") } }
    val (first, second) = tool to text
    first.run { view.load(1) { error("the tool's") } }
    second.run { view.load(1) { error("a String has none") } }
    synchronized(tool) { view.load(1) { error("a lock") } }
    tool.takeIf { true }?.let { t -> with(t) { view.load(1) { error("the tool's") } } }
    object : Runnable by Runnable({ view.load(1) { error("a delegate") } }) {}
    if (text is CharSequence) view.load(1) { error(text) }
}
