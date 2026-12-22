package test.fntypes

import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
import kotlin.contracts.*

open class Logger { fun error(message: String) = Unit; val it = 1 }
class SubLogger : Logger()
class Quiet
typealias Blk<T> = T.() -> Unit
typealias Blk2<T> = Blk<List<T>>
typealias Blk3 = Blk<Logger>
typealias BlkN = Blk<Logger>?
typealias Flip<A, B> = B.(A) -> Unit
fun interface P<T> { fun T.go() }
fun interface PS { suspend fun Logger.go() }
fun interface PX : PSup { }
interface PSup { fun Logger.go() }
fun interface PV { val x: Int get() = 1; fun Logger.go(); fun other() = Unit }
fun interface PL { fun go(l: Logger): Logger.() -> Unit }
fun ctx(l: context(Logger) () -> Unit) = Unit
fun ctx2(l: context(Logger) Quiet.() -> Unit) = Unit
fun extf(l: @ExtensionFunctionType Function1<Logger, Unit>) = Unit
fun f1(l: Function1<Logger, Unit>) = Unit
fun sus(l: suspend Logger.() -> Unit) = Unit
fun nul(l: (Logger.() -> Unit)?) = Unit
fun nulr(l: Logger?.() -> Unit) = Unit
fun blk(l: Blk<Logger>) = Unit
fun <T> blkT(t: T, l: Blk<T>) = Unit
fun blk2(l: Blk2<Int>) = Unit
fun blk3(l: Blk3) = Unit
fun blkn(l: BlkN) = Unit
fun flip(l: Flip<Quiet, Logger>) = Unit
fun flip2(l: Flip<Logger, Quiet>) = Unit
fun <T> p(l: P<T>) = Unit
fun pl(l: P<Logger>) = Unit
fun ps(l: PS) = Unit
fun px(l: PX) = Unit
fun pv(l: PV) = Unit
fun plr(l: PL) = Unit
fun <R> lam(l: () -> R): R = l()
fun <T, R> T.lam2(l: (T) -> R): R = l(this)
fun anyl(l: Any) = Unit
fun <T : Logger> bnd(l: T.() -> Unit) = Unit
fun <T> T.selfd(l: T.() -> Unit) = Unit
fun <T, U : T> two(t: T, u: U, l: U.() -> Unit) = Unit
fun ov(l: Logger.() -> Unit) = Unit
fun ov(l: Quiet.() -> Unit, x: Int = 1) = Unit
fun ov2(l: (Logger) -> Unit) = Unit
fun ov2(l: () -> Unit) = Unit
fun ov3(x: Int, l: Logger.() -> Unit) = Unit
fun ov3(x: Any, l: Quiet.() -> Unit) = Unit
fun va(vararg l: Logger.() -> Unit) = Unit
fun dfl(a: Quiet.() -> Unit = {}, b: Logger.() -> Unit = {}) = Unit
fun ret(): (Logger.() -> Unit) -> Unit = {}
class Prop { var on: Logger.() -> Unit = {}; val hook: (Logger.() -> Unit) -> Unit = {}; operator fun invoke(l: Logger.() -> Unit) = Unit; operator fun get(l: Logger.() -> Unit) = 1; companion object { operator fun invoke(l: Logger.() -> Unit) = Prop() } }
class Ct(l: Logger.() -> Unit) { constructor(x: Int, l: Quiet.() -> Unit) : this({}) }
class Gn<T>(val t: T) { fun on(l: T.() -> Unit) = this; fun <R> map(l: T.() -> R): Gn<R> = TODO(); inner class In { fun on(l: T.() -> Unit) = Unit } }
open class Bn<T> { fun on(l: T.() -> Unit) = Unit }
class Dn : Bn<Logger>()

fun f(v: ImageView, q: Quiet, flag: Boolean, l: Logger, pr: Prop, sl: SubLogger) {
    ctx { v.load(1) { error("ctx") } }
    ctx2 { v.load(1) { error("ctx2") } }
    extf { v.load(1) { error("extf") } }
    f1 { v.load(1) { error("f1") } }
    sus { v.load(1) { error("sus") } }
    nul { v.load(1) { error("nul") } }
    nulr { v.load(1) { error("nulr") } }
    blk { v.load(1) { error("blk") } }
    blkT(l) { v.load(1) { error("blkT l") } }
    blkT(q) { v.load(1) { error("blkT q") } }
    blkT(if (flag) l else q) { v.load(1) { error("blkT any") } }
    blk2 { v.load(1) { error("blk2") } }
    blk3 { v.load(1) { error("blk3") } }
    blkn { v.load(1) { error("blkn") } }
    flip { v.load(1) { error("flip") } }
    flip2 { v.load(1) { error("flip2") } }
    p<Logger> { v.load(1) { error("p") } }
    p(P<Logger> { v.load(1) { error("p2") } })
    pl { v.load(1) { error("pl") } }
    pl(P { v.load(1) { error("pl2") } })
    ps { v.load(1) { error("ps") } }
    px { v.load(1) { error("px") } }
    pv { v.load(1) { error("pv") } }
    plr { { v.load(1) { error("plr") } } }
    val x: P<Logger> = P { v.load(1) { error("x") } }
    val y: P<Logger> = lam { P { v.load(1) { error("y") } } }
    lam { l }.apply { v.load(1) { error("lam") } }
    l.lam2 { x -> q }.apply { v.load(1) { error("lam2 q") } }
    l.lam2 { x -> x }.apply { v.load(1) { error("lam2 l") } }
    blk(lam { { v.load(1) { error("blk lam") } } })
    blk(l.lam2 { { v.load(1) { error("blk lam2") } } })
    blk(if (flag) { { v.load(1) { error("blk if") } } } else lam { { v.load(1) { error("blk else lam") } } })
    anyl { v.load(1) { error("anyl") } }
    anyl(lam { { v.load(1) { error("anyl lam") } } })
    bnd<SubLogger> { v.load(1) { error("bnd") } }
    l.selfd { v.load(1) { error("selfd") } }
    q.selfd { v.load(1) { error("selfd q") } }
    two(q, l) { v.load(1) { error("two") } }
    ov { v.load(1) { error("ov") } }
    ov({ v.load(1) { error("ov 1") } }, 1)
    ov2 { v.load(1) { error("ov2") } }
    ov3(1) { v.load(1) { error("ov3 1") } }
    ov3("") { v.load(1) { error("ov3 any") } }
    va({ v.load(1) { error("va") } }, { v.load(1) { error("va 2") } })
    va(*arrayOf({ v.load(1) { error("va spread") } }))
    dfl { v.load(1) { error("dfl") } }
    dfl({ v.load(1) { error("dfl a") } })
    dfl(b = { v.load(1) { error("dfl b") } })
    dfl(a = { v.load(1) { error("dfl named a") } })
    ret()({ v.load(1) { error("ret") } })
    ret() { v.load(1) { error("ret trailing") } }
    ret().invoke { v.load(1) { error("ret invoke") } }
    pr.on = { v.load(1) { error("pr.on") } }
    pr.hook { v.load(1) { error("pr.hook") } }
    pr { v.load(1) { error("pr()") } }
    Prop { v.load(1) { error("Prop()") } }
    Prop().hook.invoke { v.load(1) { error("hook.invoke") } }
    pr[{ v.load(1) { error("pr[]") } }]
    Ct { v.load(1) { error("Ct") } }
    Ct(1) { v.load(1) { error("Ct 1") } }
    Gn(l).on { v.load(1) { error("Gn") } }.on { v.load(1) { error("Gn chain") } }
    Gn(q).map { l }.on { v.load(1) { error("Gn map") } }
    Gn(q).on { v.load(1) { error("Gn q") } }
    Gn(l).In().on { v.load(1) { error("Gn In") } }
    Dn().on { v.load(1) { error("Dn") } }
    Dn().run { on { v.load(1) { error("Dn run") } } }
    with(sl) { v.load(1) { error("sub") } }
    with(q) { with(l) { with(q) { v.load(1) { error("mid") } } } }
    listOf(l).forEach { with(it) { v.load(1) { error("it") } } }
    buildMap { put(1, l) }.values.forEach { it.apply { v.load(1) { error("buildMap") } } }
    val fnl = fun Logger.(x: Int) { v.load(1) { error("fnl") } }
    val any: Any = { v.load(1) { error("val any") } }
    val ext: Quiet.() -> Unit = { l.apply { v.load(1) { error("ext apply") } }; v.load(1) { error("ext q") } }
    (l to { v.load(1) { error("to lambda") } })
    { v.load(1) { error("called") } }()
    val c: Comparator<Logger> = Comparator { a, b -> v.load(1) { error("comparator") }; 1 }
    val c2 = object : Bn<Logger>() { init { on { v.load(1) { error("obj on") } } } }
    l.also { (it as? SubLogger)?.apply { v.load(1) { error("also cast") } } }
    l.takeIf { flag }?.apply { v.load(1) { error("takeIf") } } ?: q.apply { v.load(1) { error("elvis q") } }
}
