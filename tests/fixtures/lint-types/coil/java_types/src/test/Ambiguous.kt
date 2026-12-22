package test.amb

import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest.Builder

fun am(b: Builder.() -> Int) = Unit
fun am(b: Builder.() -> Long) = Unit
fun an(b: Builder, c: () -> Int) = Unit
fun an(b: Builder, c: () -> String) = Unit
fun ao(b: Builder, c: () -> Unit) = Unit
fun ao(b: Builder, c: () -> String) = Unit
fun ap(b: Builder, c: () -> Unit) = Unit
fun ap(b: Builder, c: (Int) -> Unit) = Unit
fun aq(b: Builder, i: Int, c: () -> Unit) = Unit
fun aq(b: Builder, i: Long, c: () -> Unit) = Unit
fun ar(b: Builder, i: Any, c: () -> Unit) = Unit
fun ar(b: Builder, i: String, c: () -> Unit) = Unit
fun at(b: Builder, i: CharSequence, c: () -> Unit) = Unit
fun at(b: Builder, i: Comparable<String>, c: () -> Unit) = Unit
class Img { fun ImageView.load(i: Int, c: () -> Int) = Unit; fun ImageView.load(i: Int, c: () -> Long) = Unit }
class U(val bs: List<Builder>, val v: ImageView, val m: Map<String, Builder>, val arr: Array<Builder>, val sq: Sequence<Builder>) {
    fun f(b: Builder, x: Int?, any: Any) {
        bs.sumOf { error("sumOf") }
        bs.sumOf { x ?: error("sumOf elvis") }
        bs.sumOf { if (x == null) error("sumOf if"); 1 }
        bs.sumOf { if (x == null) error("sumOf if else") else 1L }
        bs.maxOf { error("maxOf") }
        bs.maxOf { x ?: error("maxOf elvis") }
        bs.minOfOrNull { error("minOf") }
        bs.flatMap { error("flatMap") }
        sq.flatMap { error("flatMap sq") }
        arr.flatMap { error("flatMap arr") }
        bs.flatMap { listOf(x ?: error("flatMap elvis")) }
        bs.flatMapIndexed { _, _ -> error("flatMapIndexed") }
        bs.flatMapTo(mutableListOf<Int>()) { error("flatMapTo") }
        bs.sumBy { error("sumBy") }
        bs.maxOfWith(naturalOrder<Int>()) { error("maxOfWith") }
        bs.maxBy { error("maxBy") }
        bs.sortedBy { error("sortedBy") }
        bs.sortedWith { _, _ -> error("sortedWith") }
        bs.groupBy { error("groupBy") }
        bs.reduce { _, _ -> error("reduce") }
        bs.runningFold(1) { _, _ -> error("runningFold") }
        bs.map { error("map") }
        bs.mapNotNull { error("mapNotNull") }
        bs.onEach { error("onEach") }
        bs.find { error("find") }
        bs.first { error("first") }
        bs.count { error("count") }
        bs.zip(bs) { _, _ -> error("zip") }
        bs.zipWithNext { _, _ -> error("zwn") }
        bs.chunked(1) { error("chunked") }
        bs.filterIndexed { _, _ -> error("fi") }
        bs.takeWhile { error("tw") }
        bs.dropLastWhile { error("dl") }
        bs.elementAtOrElse(1) { error("eaoe") }
        bs.getOrElse(1) { error("goe") }
        bs.ifEmpty { error("ifEmpty") }
        bs.forEach { b -> b.let { error("nest") } }
        bs.use { error("use") }
        m.flatMap { error("m flatMap") }
        m.maxOf { error("m maxOf") }
        m.map { error("m map") }
        am { error("am") }
        am { 1 }
        an(b) { error("an") }
        ao(b) { error("ao") }
        ap(b) { error("ap") }
        ap(b) { i -> error("ap i") }
        ap(b) { it; error("ap it") }
        aq(b, 1) { error("aq") }
        aq(b, 1L) { error("aq L") }
        ar(b, "") { error("ar") }
        ar(b, 1) { error("ar 1") }
        at(b, "") { error("at") }
        with(Img()) { v.load(1) { error("img") }; v.load(1) { x ?: error("img e") } }
        b.runCatching { error("rc") }.recover { error("rec") }.fold({ error("f1") }, { error("f2") })
        b.let { error("let") }.let { error("let let") }
        b.also { it.let { error("also") } }.apply { error("app") }
        b.listener(onStart = { error("ls") }, onSuccess = { _, _ -> error("lsu") })
        b.target({ error("t1") }, { error("t2") }, { error("t3") })
        b.data(any.let { error("in data") }).build()
        b.apply { data(bs.sumOf { error("in apply") }) }
    }
}
