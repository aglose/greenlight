package test.expected

import android.widget.ImageView
import coil3.load
import test.*

class Expected(private val view: ImageView, private val flag: Boolean) {
    val typed: Log = { view.load(1) { error("property type") } }
    val typedLate: Log by lazy { { view.load(1) { error("lazy") } } }
    val getter: Log get() = { view.load(1) { error("getter") } }
    val getterBlock: Log get() { return { view.load(1) { error("getter block") } } }
    val inIf: Log = if (flag) { { view.load(1) { error("if") } } } else { { view.load(1) { error("else") } } }
    val inWhen: Log = when { flag -> { { view.load(1) { error("when") } } } else -> { { view.load(1) { error("when else") } } } }
    val inTry: Log = try { { view.load(1) { error("try") } } } catch (e: Exception) { { view.load(1) { error("catch") } } }
    val paren: Log = ({ view.load(1) { error("paren") } })
    val labeled: Log = l@{ view.load(1) { error("label") } }
    val annotated: Log = @Suppress("x") { view.load(1) { error("annotated") } }
    val cast = { view.load(1) { error("cast") } } as Log
    val listed: List<Log> = listOf({ view.load(1) { error("list") } })
    val listed2: List<Log> = listOf({ view.load(1) { error("list") } }, { view.load(1) { error("list 2") } })
    val mapped: Map<String, Log> = mapOf("a" to { view.load(1) { error("map") } })
    val pair: Pair<Int, Log> = Pair(1, { view.load(1) { error("pair") } })
    val wrapped: Wrap<Log> = Wrap({ view.load(1) { error("wrap") } })
    val wrapped2: Wrap<Log> = Wrap { view.load(1) { error("wrap trailing") } }
    val ided: Log = id { view.load(1) { error("id") } }
    val ided2 = id<Log> { view.load(1) { error("id explicit") } }
    val picked = pick(typed, { view.load(1) { error("pick") } })
    val array: Array<Log> = arrayOf({ view.load(1) { error("array") } })
    val nullable: Log? = { view.load(1) { error("nullable") } }
    val nested: () -> Log = { { view.load(1) { error("nested") } } }
    val nested2: () -> Log = { if (flag) { { view.load(1) { error("nested if") } } } else typed }
    val run: Log = run { { view.load(1) { error("run") } } }
    var v: Log = {}

    fun ret(): Log = { view.load(1) { error("return expr") } }
    fun ret2(): Log { return { view.load(1) { error("return") } } }
    fun ret3(): Log { if (flag) return { view.load(1) { error("return") } } else return id { view.load(1) { error("return id") } } }
    fun def(l: Log = { view.load(1) { error("default") } }) = Unit
    fun <T : Log> gen(l: T) = Unit

    fun assign(other: Expected, map: MutableMap<String, Log>, list: MutableList<Log>, l: Log?) {
        v = { view.load(1) { error("assign") } }
        this.v = { view.load(1) { error("assign this") } }
        other.v = { view.load(1) { error("assign other") } }
        map["a"] = { view.load(1) { error("index assign") } }
        list += { view.load(1) { error("plus assign") } }
        list.add { view.load(1) { error("add") } }
        list[0] = { view.load(1) { error("list set") } }
        view - { view.load(1) { error("minus") } }
        view logging { view.load(1) { error("infix") } }
        view[{ view.load(1) { error("index") } }]
        view[1] = { view.load(1) { error("set") } }
        view += { view.load(1) { error("plusAssign") } }
        { view.load(1) { error("in") } } in view
        val r = view..{ view.load(1) { error("range") } }
        val c = view < { view.load(1) { error("compare") } }
        val e: Log = l ?: { view.load(1) { error("elvis") } }
        val local: Log
        local = { view.load(1) { error("later") } }
        val (a, b: Log) = Pair<Int, Log>(1, { view.load(1) { error("destr") } })
        logs { view.load(1) { error("member extension sam") } }
        logs(Logs { view.load(1) { error("member extension sam ctor") } })
        val sam = Logs { it.load(1) { error("member extension sam ctor") } }
        val anon = fun Logger.() { view.load(1) { error("anon fun") } }
        val anon2 = fun Logger.() = view.load(1) { error("anon fun expr") }
        fun Logger.localExt() { view.load(1) { error("local ext") } }
        val o = object : TakesLog({ view.load(1) { error("super arg") } }) {}
        class Loc : TakesLog({ view.load(1) { error("super arg local") } })
        val fnv: (Log) -> Unit = {}
        fnv { view.load(1) { error("function value") } }
        fnv({ view.load(1) { error("function value") } })
        fnv.invoke { view.load(1) { error("function value invoke") } }
        val w = when (val x: Log = { view.load(1) { error("when subject") } }) { else -> 1 }
        typed(object : Logger() { val x = view.load(1) { error("object super member") } })
        val two: LogOf = { it.load(1) { error("two") } }
        val d = Logger::class
    }
}

val top: Log = { ImageView(null).load(1) { error("top") } }
class Sup(view: ImageView) : TakesLog({ view.load(1) { error("super") } })
class Sup2 : TakesLog { constructor(view: ImageView) : super({ view.load(1) { error("ctor super") } }) }
enum class En(val l: Log) { A({ ImageView(null).load(1) { error("enum") } }) }
class Del(view: ImageView) : Comparable<String> by view.load(1, { error("class delegate") }) as Comparable<String>
class Defv(view: ImageView, val l: Log = { view.load(1) { error("ctor default") } })
