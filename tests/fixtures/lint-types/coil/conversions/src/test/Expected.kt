package test.pos

import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest.Builder

class Logger { fun error(m: String) = Unit; var on: Log? = null; val all = mutableListOf<Log>() }
typealias Log = Logger.() -> Unit
typealias Lg<T> = T.() -> Unit
class Hook { operator fun invoke(l: Log) = Unit; operator fun plusAssign(l: Log) = Unit; operator fun set(i: Int, l: Log) = Unit; operator fun get(l: Log) = 1; infix fun on(l: Log) = this; operator fun contains(l: Log) = true; operator fun plus(l: Log) = this; operator fun provideDelegate(a: Any?, b: Any?) = lazy { 1 }; operator fun unaryPlus() = Unit; operator fun Log.unaryPlus() = Unit; operator fun String.invoke(l: Log) = Unit }
interface Cfg { var l: Log; fun g(): Log; val p: Log? }
fun opt(a: Int = 0, l: Log = {}, m: () -> Unit = {}) = Unit
fun two(l: Log, m: () -> Unit) = Unit
fun va(vararg l: Log) = Unit
fun nn(l: Log?) = Unit
fun ret(l: () -> Log) = Unit
fun retn(l: (Int) -> (Int) -> Log) = Unit
fun <T> bld(l: Lg<T>, t: T) = Unit
fun <T> bld2(t: T, l: Lg<T>) = Unit
fun <T> T.cfg(l: T.() -> Unit): T = this
fun <T : Any> new(k: kotlin.reflect.KClass<T>, l: T.() -> Unit) = Unit
inline fun <reified T> make(l: T.() -> Unit) = Unit
fun <T, R> T.tr(l: T.() -> R): R = l()
fun <T> list(l: MutableList<T>.() -> Unit): List<T> = TODO()
fun ov(l: Log) = Unit
fun ov(l: (Int, Int) -> Unit) = Unit
fun ov2(a: Int, l: Log) = Unit
fun ov2(a: String, l: () -> Unit) = Unit
fun ov3(a: Any, l: () -> Unit) = Unit
fun ov3(a: String, l: Log) = Unit
fun ov4(l: () -> Unit) = Unit
fun ov4(l: Log) = Unit
class Dsl { fun log(l: Log) = Unit; val nested = Logger(); fun Logger.inner(l: Log) = Unit; fun sub(l: Dsl.() -> Unit) = Unit }
class Gen<T>(val t: T) { fun with(l: T.() -> Unit) = Unit; fun <R> map(l: (T) -> R): Gen<R> = TODO(); fun also2(l: Gen<T>.(T) -> Unit) = this }
open class Bs(l: Log)
class Uses(val v: ImageView, val h: Hook, val c: Cfg, val g: Gen<Logger>, val m: MutableMap<String, Log>) : Bs({ error("super arg") }) {
    var fld: Log = {}
    var nfld: Log? = null
    val byl: Log by lazy<Log> { { v.load(1) { error("lazy") } } }
    val dflt: Log get() = when (fld) { nfld -> { { v.load(1) { error("when get") } } } else -> fld }
    fun rt(): Log { return { v.load(1) { error("return") } } }
    fun rt2(): Log = { v.load(1) { error("expr") } }
    fun rt3(b: Boolean): Log? { if (b) return { v.load(1) { error("return2") } }; return run { return@run { v.load(1) { error("return run") } } } }
    fun dfl(l: Log = { v.load(1) { error("default") } }) = Unit
    fun f(b: Boolean, lg: Logger, d: Dsl) {
        fld = { v.load(1) { error("assign") } }
        nfld = { v.load(1) { error("assign n") } }
        this.fld = { v.load(1) { error("assign this") } }
        c.l = { v.load(1) { error("assign c") } }
        lg.on = { v.load(1) { error("assign on") } }
        lg.on = if (b) { { v.load(1) { error("assign if") } } } else null
        fld = nfld ?: { v.load(1) { error("elvis") } }
        var loc: Log = {}
        loc = { v.load(1) { error("assign loc") } }
        val loc2: Log?
        loc2 = { v.load(1) { error("assign loc2") } }
        h { v.load(1) { error("invoke") } }
        h += { v.load(1) { error("plusAssign") } }
        h[1] = { v.load(1) { error("set") } }
        h[{ v.load(1) { error("get") } }]
        h on { v.load(1) { error("infix") } } on { v.load(1) { error("infix2") } }
        ({ v.load(1) { error("in") } } as Log) in h
        h + { v.load(1) { error("plus") } }
        with(h) { +{ v.load(1) { error("unary") } }; "x" { v.load(1) { error("str invoke") } } }
        m["a"] = { v.load(1) { error("map set") } }
        m.put("a") { v.load(1) { error("map put") } }
        m.getOrPut("a") { { v.load(1) { error("getOrPut") } } }
        m.getOrElse("a") { { v.load(1) { error("getOrElse") } } }
        m += "a" to { v.load(1) { error("to") } }
        lg.all += { v.load(1) { error("list plus") } }
        lg.all.add { v.load(1) { error("list add") } }
        lg.all.add(0, { v.load(1) { error("list add 0") } })
        opt { v.load(1) { error("opt trailing") } }
        opt(1, { v.load(1) { error("opt 2nd") } })
        opt(l = { v.load(1) { error("opt named") } })
        opt(m = {}, l = { v.load(1) { error("opt named 2") } })
        opt(l = {}) { v.load(1) { error("opt m") } }
        two({ v.load(1) { error("two a") } }) { v.load(1) { error("two b") } }
        two(m = { v.load(1) { error("two m") } }, l = { v.load(1) { error("two l") } })
        va({ v.load(1) { error("va") } }, { v.load(1) { error("va 2") } })
        nn { v.load(1) { error("nn") } }
        ret { { v.load(1) { error("ret") } } }
        ret { if (b) return@ret { v.load(1) { error("ret labeled") } }; { v.load(1) { error("ret last") } } }
        ret { try { { v.load(1) { error("ret try") } } } finally { } }
        ret { b.let { { v.load(1) { error("ret let") } } } }
        ret(fun(): Log { return { v.load(1) { error("ret fun") } } })
        ret(fun() = { v.load(1) { error("ret fun expr") } })
        retn { { { v.load(1) { error("retn") } } } }
        bld({ v.load(1) { error("bld") } }, lg)
        bld2(lg) { v.load(1) { error("bld2") } }
        bld<Logger>({ v.load(1) { error("bld t") } }, lg)
        lg.cfg { v.load(1) { error("cfg") } }.cfg { v.load(1) { error("cfg 2") } }
        new(Logger::class) { v.load(1) { error("new") } }
        make<Logger> { v.load(1) { error("make") } }
        lg.tr { v.load(1) { error("tr") } }
        lg.tr { this }.tr { v.load(1) { error("tr tr") } }
        list<Logger> { v.load(1) { error("list") }; first().run { v.load(1) { error("list run") } } }
        ov { v.load(1) { error("ov") } }
        ov2(1) { v.load(1) { error("ov2") } }
        ov2("") { v.load(1) { error("ov2 s") } }
        ov3("") { v.load(1) { error("ov3") } }
        ov3(1) { v.load(1) { error("ov3 1") } }
        ov4 { v.load(1) { error("ov4") } }
        d.log { v.load(1) { error("dsl") } }
        with(d) { log { v.load(1) { error("dsl with") } }; nested.inner { v.load(1) { error("dsl inner") } }; sub { sub { log { v.load(1) { error("dsl sub") } }; v.load(1) { error("dsl none") } } } }
        g.with { v.load(1) { error("gen") } }
        g.map { it.on }.with { v.load(1) { error("gen map") } }
        g.map { it }.with { v.load(1) { error("gen map it") } }
        g.map { 1 }.with { v.load(1) { error("gen map 1") } }
        g.also2 { it.tr { v.load(1) { error("also2") } } }.with { v.load(1) { error("also2 with") } }
        g.t.apply { v.load(1) { error("g.t") } }
        g.run { t.apply { v.load(1) { error("g run t") } } }
        listOf(lg).forEach { it.apply { v.load(1) { error("each") } } }
        listOf(lg).firstOrNull()?.apply { v.load(1) { error("first") } }
        listOf(lg).map { it to 1 }.forEach { (a, _) -> a.apply { v.load(1) { error("destr") } } }
        for (x in listOf(lg)) with(x) { v.load(1) { error("for") } }
        for ((i, x) in listOf(lg).withIndex()) with(x) { v.load(1) { error("for idx") } }
        (lg to 1).first.run { v.load(1) { error("pair first") } }
        val (q, w) = lg to 1
        q.run { v.load(1) { error("destr val") } }
        w.run { v.load(1) { error("destr val 1") } }
        val fn = fun Logger.() { v.load(1) { error("anon fun ext") } }
        val fn2 = fun() { v.load(1) { error("anon fun") } }
        nn(fun Logger.() { v.load(1) { error("anon fun nn") } })
        fun Logger.lf() { v.load(1) { error("local ext") } }
        fun Logger.lf2() = v.load(1) { error("local ext2") }
        object { val Logger.x get() = v.load(1) { error("ext prop") }; fun Logger.y() = v.load(1) { error("ext mem") } ; val y = v.load(1) { error("obj prop") } }
        lateinit var li: Logger
        li.run { v.load(1) { error("lateinit") } }
        sequence { yield(lg) }.first().run { v.load(1) { error("sequence") } }
        lazy { lg }.value.run { v.load(1) { error("lazy value") } }
        runCatching { lg }.getOrNull()?.run { v.load(1) { error("runCatching") } }
        runCatching { lg }.onSuccess { it.run { v.load(1) { error("onSuccess") } } }.onFailure { it.run { v.load(1) { error("onFailure") } } }
        buildList { add(lg) }.first().run { v.load(1) { error("buildList") } }
        arrayOf(lg)[0].run { v.load(1) { error("array") } }
        mapOf(1 to lg)[1]!!.run { v.load(1) { error("map") } }
        mapOf(1 to lg).values.single().run { v.load(1) { error("map values") } }
        mapOf(lg to 1).forEach { (k, x) -> k.run { v.load(1) { error("map k") } }; x.run { v.load(1) { error("map v") } } }
        listOf(1).fold(lg) { a, _ -> a.run { v.load(1) { error("fold") } }; a }.run { v.load(1) { error("folded") } }
        (if (b) lg else null)?.run { v.load(1) { error("if lg") } }
        (if (b) lg else "x").run { v.load(1) { error("if lg x") } }
        (nfld ?: lg).run { v.load(1) { error("elvis any") } }
        lg.takeIf { b }?.run { v.load(1) { error("takeIf") } }
        lg.let { x -> x }.run { v.load(1) { error("let") } }
        lg.also { it.run { v.load(1) { error("also") } } }
        synchronized(lg) { v.load(1) { error("sync") } }
        lg.runCatching { v.load(1) { error("rc") } }
        b.let { lg }.run { v.load(1) { error("b let lg") } }
        b.run { if (this) lg else Logger() }.run { v.load(1) { error("b run lg") } }
        b.let { if (it) return@let lg; 1 }.run { v.load(1) { error("b let mixed") } }
        generateSequence(lg) { it }.forEach { it.run { v.load(1) { error("genseq") } } }
        context(lg) { v.load(1) { error("context fn") } }
        v.apply { load(1) { lg.apply { v.load(1) { error("nest") } } } }
    }
}
