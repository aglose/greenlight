package test.infer

import android.content.Context
import android.view.View
import android.widget.ImageView
import android.widget.TextView
import lib.*
import lib.load
import coil3.load

class ImageViewLoader { fun load(f: () -> Unit) = Unit }
class Q { fun pick(x: String): Quiet = Quiet(); fun pick(x: Any): Logger = Logger()
  fun f(l: ImageViewLoader) { with(pick("a")) { l.load { error("Q1") } }; with(pick(1)) { l.load { error("Q2") } }; with(pick("a", 1)) { l.load { error("Q3") } }; with(pick("a", "b", "c")) { l.load { error("Q4") } } } }
fun f(l: ImageViewLoader, o: Ops, iv: ImageView, cs: CharSequence, any: Any, n: Number, sh: Short, ch: Char) {
    with(pick("a")) { l.load { error("1") } }
    with(pick(cs)) { l.load { error("2") } }
    with(pick(any)) { l.load { error("3") } }
    with(pick(1)) { l.load { error("4") } }
    with(pick(1L)) { l.load { error("5") } }
    with(pick(sh)) { l.load { error("6") } }
    with(pick(ch)) { l.load { error("7") } }
    with(pick(n)) { l.load { error("8") } }
    with(pick { }) { l.load { error("9") } }
    with(pick { x -> }) { l.load { error("10") } }
    with(pick(3000000000)) { l.load { error("11") } }
    with(pick(1 + 1)) { l.load { error("12") } }
    with(pick("a" + 1)) { l.load { error("13") } }
    with(pick("a", 1)) { l.load { error("14") } }
    with(pick("a", "b")) { l.load { error("15") } }
    with(pick()) { l.load { error("16") } }
    with(gen("a")) { l.load { error("17") } }
    with(gen(any)) { l.load { error("18") } }
    with(gen(1)) { l.load { error("19") } }
    with("a".ex()) { l.load { error("20") } }
    with(1.ex()) { l.load { error("21") } }
    with(listOf(1).ex()) { l.load { error("22") } }
    with(setOf(1).ex()) { l.load { error("23") } }
    with(arrayOf(1).ex()) { l.load { error("24") } }
    with(Holder.a) { l.load { error("a") } }
    with(Holder.b) { l.load { error("b") } }
    with(Holder.c) { l.load { error("c") } }
    with(Holder.d) { l.load { error("d") } }
    with(Holder.e) { l.load { error("e") } }
    with(Holder.f) { l.load { error("f") } }
    with(Holder.g) { l.load { error("g") } }
    with(Holder.h) { l.load { error("h") } }
    with(Holder.i) { l.load { error("i") } }
    with(Holder.j) { l.load { error("j") } }
    with(Holder.k) { l.load { error("k") } }
    with(Holder.l) { l.load { error("l") } }
    with(Holder.m) { l.load { error("m") } }
    with(Holder.n) { l.load { error("n") } }
    with(Holder.o) { l.load { error("o") } }
    with(Holder.p) { l.load { error("p") } }
    with(Holder.q) { l.load { error("q") } }
    with(Holder.r) { l.load { error("r") } }
    with(Holder.s()) { l.load { error("s") } }
    with(Holder.t()) { l.load { error("t") } }
    with(Holder.u()) { l.load { error("u") } }
    with(Holder.nul) { l.load { error("nul") } }
    (o + 1).load { error("30") }
    (o + "a").load { error("31") }
    o[1].load { error("32") }
    o["a"].load { error("33") }
    o(1).load { error("34") }
    o("a").load { error("35") }
    (-o).load { error("36") }
    (!o).load { error("37") }
    val (tv, im) = o
    tv.load { error("38") }
    im.load { error("39") }
    (o and "a").load { error("40") }
    (o and 1).load { error("41") }
    for (x in o) with(x) { l.load { error("42") } }
    with(o..1) { l.load { error("43") } }
    (o..1).forEach { it.apply { l.load { error("44") } } }
    var w: View = iv
    w.load { error("45") }
    w = TextView(null)
    w.load { error("46") }
    val c: View = ImageView(null)
    c.load { error("47") }
    val d = iv as View
    d.load { error("48") }
    val e = when { any == 1 -> iv; else -> TextView(null) }
    e.load { error("49") }
    iv.parent.let { it as? ImageView }?.load { error("50") }
    iv.findViewById<ImageView>(1).load { error("51") }
    iv.findViewById<View>(1).load { error("52") }
    val g: ImageView = iv.findViewById(1)
    g.load { error("53") }
    iv.rootView.findViewById<TextView>(1).load { error("54") }
    listOf(iv, TextView(null)).random().load { error("55") }
    listOf<View>(iv).first().load { error("56") }
    listOf(iv).map { it.parent }.first().let { l.load { error("57") } }
    sequenceOf(iv).mapNotNull { it as View }.first().load { error("58") }
    listOf(1, "a").map { pick(it) }.first().run { l.load { error("59") } }
    listOf("a").map { pick(it) }.first().run { l.load { error("60") } }
    listOf("a").map(::Logger2).first().run { l.load { error("61") } }
    listOf(cs).fold(Quiet()) { a, b -> a }.run { l.load { error("62") } }
    listOf(cs).fold(Any()) { a, b -> pick(b) }.run { l.load { error("63") } }
    generateSequence(Logger()) { it }.first().run { l.load { error("64") } }
    listOf(Quiet(), Logger()).first().run { l.load { error("65") } }
    mapOf(1 to Logger())[1].run { l.load { error("66") } }
    mapOf(1 to Logger())[1]?.run { l.load { error("67") } }
    arrayOf(Logger())[0].run { l.load { error("68") } }
    (any as? Logger ?: Quiet()).run { l.load { error("69") } }
    (any as? Logger ?: return).run { l.load { error("70") } }
    try { Logger() } catch (e: Exception) { null }.run { l.load { error("71") } }
    listOf(Logger()).associateWith { it }.map { (k, v) -> v }.first().run { l.load { error("72") } }
    listOf(Logger()).zip(listOf(1)).first().first.run { l.load { error("73") } }
    listOf(Logger()).withIndex().forEach { (i, v) -> v.run { l.load { error("74") } } }
    listOf(Logger()).partition { true }.first.first().run { l.load { error("75") } }
    listOf(listOf(Logger())).flatten().first().run { l.load { error("76") } }
    listOf(Logger()).toTypedArray().first().run { l.load { error("77") } }
    listOf(1).associate { it to Logger() }.values.first().run { l.load { error("78") } }
    listOf(1).firstNotNullOf { Logger() }.run { l.load { error("79") } }
    kotlin.run { Logger() }.run { l.load { error("80") } }
    Logger().takeIf { true }?.run { l.load { error("81") } }
    Logger().takeIf { true }.let { it ?: Quiet() }.run { l.load { error("82") } }
    compareValues(1, 2).run { l.load { error("83") } }
    ThreadLocal.withInitial { Logger() }.get().run { l.load { error("84") } }
    java.util.Optional.of(Logger()).get().run { l.load { error("85") } }
    java.util.concurrent.atomic.AtomicReference(Logger()).get().run { l.load { error("86") } }
    java.util.concurrent.atomic.AtomicReference<Logger>().get()?.run { l.load { error("87") } }
}
class Logger2(s: String) : Logger()
