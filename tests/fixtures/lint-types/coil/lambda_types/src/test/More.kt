package test.more

import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
import coil3.request.ImageRequest.Builder
import java.util.function.Consumer

open class Logger { fun error(message: String) = Unit }
interface Sink { fun error(message: String) }
interface Plain
typealias Log = Logger.() -> Unit

fun final(view: ImageView, b: Builder, s: String, i: Int, v: ImageView, o: ImageRequest) {
    if (b is Sink) b.apply { error("final builder as a sink") }
    if (b is Plain) b.apply { error("final builder as plain") }
    if (b is Sink) with(b) { view.load(1) { error("with") } }
    if (b is Sink) b.let { error("let") }
    if (b is Plain) b.let { error("let") }
    if (v is Sink) v.load(1) { error("view as sink") }
    if (v is Plain) v.load(1) { error("view as plain") }
    if (v is Plain) v.apply { load(1) { error("view as plain") } }
    if (v is Sink) v.apply { load(1) { error("view as sink") } }
    if (s is coil3.Image) view.load(1) { error(s) }
    if (i is coil3.Image) view.load(1) { error(i) }
    if (o is Sink) with(o) { view.load(1) { error("request as sink") } }
    view.load(1) { if (this is Plain) error("plain") }
    view.load(1) { if (this !is Sink) return@load; error("after return") }
    view.load(1) { this as Sink; error("after as") }
    view.load(1) { (this as? Sink)?.let { error("safe") } }
}
class Fin { fun f(view: ImageView) { if (this is Sink) view.load(1) { error("final this") } } }
fun String.ext(view: ImageView) { if (this is Sink) view.load(1) { error("final receiver") } }

fun consumers(view: ImageView, l: List<Logger>, m: Map<Logger, Int>, c: Context, flag: Boolean, log: Logger, any: Any) {
    l.forEach(Consumer { view.load(1) { error("java consumer") } })
    l.forEach { view.load(1) { error("it") } }
    l.forEach { it.run { view.load(1) { error("it run") } } }
    l.first().apply { view.load(1) { error("apply") } }
    l.map { it.sub() }.first().apply { view.load(1) { error("mapped apply") } }
    l.fold(log) { a, b -> a }.apply { view.load(1) { error("fold apply") } }
    m.keys.first().apply { view.load(1) { error("key") } }
    m.entries.first().key.apply { view.load(1) { error("entry") } }
    (if (flag) log else null)?.apply { view.load(1) { error("if") } }
    (if (flag) log else any).apply { view.load(1) { error("if any") } }
    listOf(log, any).first().apply { view.load(1) { error("list any") } }
    listOf(log, log).first().apply { view.load(1) { error("list log") } }
    any.let { log }.apply { view.load(1) { error("let result") } }
    run { log }.apply { view.load(1) { error("run result") } }
    run { if (flag) return@run log; log }.apply { view.load(1) { error("run result") } }
    with(any) { log }.run { view.load(1) { error("with result") } }
    runCatching { log }.getOrThrow().run { view.load(1) { error("result") } }
    lazy { log }.value.run { view.load(1) { error("lazy") } }
    val x by lazy { log }
    x.run { view.load(1) { error("by lazy") } }
    val y = object : Logger() {}
    y.run { view.load(1) { error("object") } }
    val z = l.associateBy { it.toString() }
    z["a"]?.run { view.load(1) { error("map get") } }
    z.getValue("a").run { view.load(1) { error("map getValue") } }
    l.firstOrNull { it == log }.let { it ?: return }.run { view.load(1) { error("elvis return") } }
    l.firstOrNull { it == log }?.also { it.run { view.load(1) { error("also") } } }
    Pair(log, 1).let { (a, b) -> a.run { view.load(1) { error("destructured") } } }
    log.to(1).first.run { view.load(1) { error("to") } }
    l.sortedBy { it.hashCode() }.maxByOrNull { it.hashCode() }!!.run { view.load(1) { error("max") } }
    l.groupBy { it.hashCode() }.values.flatten().single().run { view.load(1) { error("flatten") } }
    sequence { yield(log) }.first().run { view.load(1) { error("sequence builder") } }
    buildList { add(log) }.first().run { view.load(1) { error("buildList") } }
    buildList { add(log); first().run { view.load(1) { error("inside buildList") } } }
    make { it.run { view.load(1) { error("generic") } } }
    conf<Logger> { view.load(1) { error("reified conf") } }
    conf2(log) { view.load(1) { error("conf2") } }
    conf3(l) { view.load(1) { error("conf3") } }
    Conf(log).run { view.load(1) { error("Conf run") } }
    Conf(log).go { view.load(1) { error("Conf go") } }
    Conf(any).go { view.load(1) { error("Conf any go") } }
    Conf<Logger>(log).value.run { view.load(1) { error("Conf value") } }
    val blk: Log = {}
    blk.let { it(log) }
    val e = (if (flag) blk else ({ view.load(1) { error("paren else") } }))
    flows(view, flag, log)
}
fun Logger.sub() = this
fun make(l: (Logger) -> Unit) = Unit
fun <T> conf(l: T.() -> Unit) = Unit
fun <T> conf2(t: T, l: T.() -> Unit) = Unit
fun <T> conf3(t: Iterable<T>, l: T.() -> Unit) = Unit
class Conf<T>(val value: T) { fun go(l: T.() -> Unit) = Unit }
fun flows(view: ImageView, flag: Boolean, log: Logger): Any? {
    var f: Log? = null
    f = f ?: { view.load(1) { error("elvis") } }
    val g: Log = if (flag) { val k = 1; { view.load(1) { error("semicolon?") } } } else { log.run { { view.load(1) { error("run in else") } } } }
    val h: Log = log.let { { view.load(1) { error("let result") } } }
    val i: Log = flag.let { b -> if (b) { { view.load(1) { error("deep 1") } } } else { try { { view.load(1) { error("deep 2") } } } finally { } } }
    val j: () -> Log = fun(): Log { return { view.load(1) { error("anon ret") } } }
    val k: () -> Log = fun(): Log = { view.load(1) { error("anon expr") } }
    val m: Log = when (flag) { true -> { view.load(1) { error("brace is block") }; {} } false -> ({ view.load(1) { error("paren branch") } }) }
    val n = remember<Log> { { view.load(1) { error("remember explicit") } } }
    val o: Log = remember { { view.load(1) { error("remember") } } }
    take(remember { { view.load(1) { error("remember arg") } } })
    takeAny(remember { { view.load(1) { error("remember any arg") } } })
    val p = remember { { view.load(1) { error("remember no type") } } }
    remember { { view.load(1) { error("remember statement") } } }
    listOf<Log>({ view.load(1) { error("explicit list") } })
    mutableListOf(f).add { view.load(1) { error("mutable add") } }
    take(flag.run { { view.load(1) { error("run arg") } } })
    val q = listOf({ view.load(1) { error("list no type") } })
    val r = listOf({ view.load(1) { error("list no type 1") } }, { view.load(1) { error("list no type 2") } })
    return { view.load(1) { error("return any") } }
}
fun <T> remember(c: () -> T): T = c()
fun take(l: Log) = Unit
fun takeAny(l: Any) = Unit

abstract class Scr { abstract val l: Log; open fun k(): Log = {}; var ll: Log? = null; val ls = mutableListOf<Log>() }
class ScrI(val view: ImageView) : Scr() {
    override val l: Log = { view.load(1) { error("override prop") } }
    override fun k() : Log = { view.load(1) { error("override fun") } }
    fun f() { ll = { view.load(1) { error("inherited var") } }; ls += { view.load(1) { error("inherited list") } } }
    val m = object : Scr() { override val l: Log get() = { view.load(1) { error("object override prop") } } 
      override val ll2 = 1 }
}
class ScrJ(val view: ImageView) : Scr() {
    override val l = { _: Logger -> view.load(1) { error("override inferred") }; Unit }
}
