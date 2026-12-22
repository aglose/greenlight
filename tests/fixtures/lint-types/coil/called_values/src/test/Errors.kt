package test.vals2

import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest.Builder

typealias Er = (String) -> Unit
class Inv { operator fun invoke(m: String) = Unit; fun plain() = 1 }
open class Op
class OpInv : Op() { operator fun invoke(m: String) = Unit; fun error(m: String) = Unit }
data class Two(val a: Er, val b: String)
class Uses(val v: ImageView, val any: Any, val fs: List<Er>, val two: Two) {
    fun a1(error: Any) { error as Er; v.load(1) { error("a1") } }
    fun a2(error: Any?) { if (error is Inv) v.load(1) { error("a2") } }
    fun a3(error: Op) { if (error is OpInv) v.load(1) { error("a3") } else v.load(1) { error("a3 else") } }
    fun a4(error: Op) { when (error) { is OpInv -> v.load(1) { error("a4") } } }
    fun a5(error: Op) { if (error !is OpInv) return; v.load(1) { error("a5") } }
    fun a6(error: Op) { v.load(1) { if (error is OpInv) error("a6"); error as OpInv; error("a6b") } }
    fun a7(error: Any) { val x = error as? Inv ?: return; v.load(1) { error("a7") } }
    fun a8(error: Any, i: Inv) { if (error == i) v.load(1) { error("a8") }; if (error === i) v.load(1) { error("a8b") } }
    fun a9(error: Any) { require(error is Inv); v.load(1) { error("a9") } }
    fun b1(error: Any) { (error as Inv).plain(); v.load(1) { error("b1") } }
    fun b2() { var error: Any = 1; error = Inv(); v.load(1) { error("b2") } }
    fun b3() { var error: Any = Inv(); error("b3o"); error = 1 }
    fun b4() { val error: Any; error = Inv(); v.load(1) { error("b4") } }
    fun b5() { val error: Any = Inv(); v.load(1) { error("b5") } }
    fun b6() { for (error in fs) v.load(1) { error("b6") } }
    fun b7() { fs.forEach { error -> v.load(1) { error("b7") } } }
    fun b8() { fs.forEachIndexed { error, _ -> v.load(1) { error("b8") } } }
    fun b9() { val (error, x) = two; v.load(1) { error("b9") } }
    fun c1() { val (x, error) = two; v.load(1) { error("c1") } }
    fun c2() { listOf(two).forEach { (error, x) -> v.load(1) { error("c2") } } }
    fun c3() { listOf(two).forEach { (x, error) -> v.load(1) { error("c3") } } }
    fun c4() { when (val error = any) { is Inv -> v.load(1) { error("c4") }; else -> v.load(1) { error("c4e") } } }
    var p: Er = {}
        set(error) { v.load(1) { error("setter") } }
    var q: String = ""
        set(error) { v.load(1) { error("setter q") } }
    fun c5(error: Er? = null) { v.load(1) { error("c5") } }
    fun c6(error: Er?) { if (error == null) return; v.load(1) { error("c6") } }
    fun c7(error: suspend (String) -> Unit) { v.load(1) { error("c7") } }
    fun c8(error: Builder.() -> Unit) { v.load(1) { error("c8") }; v.load(1) { error() } }
    fun c9(error: () -> Unit) { v.load(1) { error("c9") } }
    fun d1(vararg error: Er) { v.load(1) { error("d1") }; for (error in error) v.load(1) { error("d1b") } }
    fun <T : Er> d2(error: T) { v.load(1) { error("d2") } }
    fun <T : Any> d3(error: T) { if (error is Inv) v.load(1) { error("d3") }; v.load(1) { error("d3b") } }
    fun <T> d4(error: T) { v.load(1) { error("d4") } }
    fun d5(error: Class<Inv>) { v.load(1) { error("d5") } }
    fun d6(error: dynamic) { v.load(1) { error("d6") } }
    fun d7(error: Missing) { v.load(1) { error("d7") } }
    fun d8(error: List<Missing>) { v.load(1) { error("d8") } }
    fun d9() { val error = ::println; v.load(1) { error("d9") } }
    fun e1() { val error = v::setTag; v.load(1) { error("e1") } }
    fun e2() { val error = fun(s: String) = 1; v.load(1) { error("e2") } }
    fun e3() { val error = if (any is Inv) any else null; v.load(1) { error("e3") } }
    fun e4() { val error by lazy { Inv() }; v.load(1) { error("e4") } }
    fun e5() { val error by lazy { "x" }; v.load(1) { error("e5") } }
    fun e6() { val error = object : (String) -> Unit { override fun invoke(s: String) = Unit }; v.load(1) { error("e6") } }
    fun e7() { val error = object { fun x() = 1 }; v.load(1) { error("e7") } }
    fun e8() { v.load(1) { val f = { error("e8 before") }; val error = 1; error("e8") } }
    fun e9() { v.load(1) { error("e9 before"); fun error(s: String) = Unit; error("e9") } }
    fun f1() { any.let { error -> if (error is Inv) v.load(1) { error("f1") } } }
    fun f2() { (any as? Inv)?.let { error -> v.load(1) { error("f2") } } }
    fun f3() { (any as? Inv)?.run { v.load(1) { error("f3") } } }
    fun f4(o: Op) { if (o is OpInv) with(o) { v.load(1) { error("f4") } } }
    fun f5(o: Op) { (o as OpInv).apply { v.load(1) { error("f5") } } }
    fun f6(o: Op) { o.apply { if (this is OpInv) v.load(1) { error("f6") } } }
    fun f7(o: Op) { o.apply { this as OpInv; v.load(1) { error("f7") } } }
    fun f8(o: Op) = when (o) { is OpInv -> o.run { v.load(1) { error("f8") } }; else -> o.run { v.load(1) { error("f8e") } } }
    fun f9(o: Any) { if (o is OpInv || o is Inv) with(o) { v.load(1) { error("f9") } } }
    context(error: Er) fun g1() { v.load(1) { error("g1") } }
    context(error: String) fun g2() { v.load(1) { error("g2") } }
    context(_: OpInv) fun g3() { v.load(1) { error("g3") } }
    inner class Mem(val error: Any) { fun g() { if (error is Inv) v.load(1) { error("mem") }; error as Inv; v.load(1) { error("mem2") } } ; val x = if (error is Inv) v.load(1) { error("mem3") } else Unit }
    inner class Mem2(val load: Any) { fun g() { load as ImageView.(Int, () -> Unit) -> Unit; v.load(1) { error("mem load") } } }
}
