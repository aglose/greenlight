package test.flow

import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.Image
import coil3.load
import coil3.request.ImageRequest.Builder

fun View.load(f: Float, b: () -> Unit) = Unit
fun Any?.go(b: () -> Unit) = Unit
fun <T> T.gt(b: () -> Unit) = Unit
fun later(b: () -> Unit) = Unit
class Inv { operator fun invoke(m: String) = Unit }
open class Fl(val c: Context, val img: Image, val bd: Builder, val any: Any) {
    var mv: View = View(c)
    open val ov: View = View(c)
    val gv: View get() = View(c)
    val dv: View by lazy { View(c) }
    val fv: View = View(c)
    private var pv: View? = null
    lateinit var lv: View
    fun a() {
        if (mv is ImageView) mv.load(1f) { error("mv") }
        if (ov is ImageView) ov.load(1f) { error("ov") }
        if (gv is ImageView) gv.load(1f) { error("gv") }
        if (dv is ImageView) dv.load(1f) { error("dv") }
        if (fv is ImageView) fv.load(1f) { error("fv") }
        if (pv is ImageView) pv?.load(1f) { error("pv") }
        if (lv is ImageView) lv.load(1f) { error("lv") }
        (mv as ImageView).load(1f) { error("mv as") }
        mv as ImageView; mv.load(1f) { error("mv as stmt") }
        this.mv = ImageView(c); mv.load(1f) { error("mv assigned") }
        if (this.fv is ImageView) fv.load(1f) { error("this.fv") }
        if (fv is ImageView) this.fv.load(1f) { error("fv this") }
        if (any is Builder) any.go { error("any member") }
        if (any is Fl && any.fv is ImageView) any.fv.load(1f) { error("chain") }
        if (any is Fl && any.mv is ImageView) any.mv.load(1f) { error("chain mv") }
    }
    fun b(w: View, a: Any, n: Any?) {
        val x: View = ImageView(c); x.load(1f) { error("val init") }
        var y: View = ImageView(c); y.load(1f) { error("var init") }
        y = View(c); y.load(1f) { error("var reset") }
        y = ImageView(c); y.load(1f) { error("var again") }
        var z: View = w
        if (z is ImageView) { z = View(c); z.load(1f) { error("reset in if") } }
        if (z is ImageView) { later { z.load(1f) { error("captured") } }; z = w }
        var u: View = w
        if (u is ImageView) { later { u.load(1f) { error("captured never reset") } } }
        var t: View = w
        later { t = View(c) }
        if (t is ImageView) t.load(1f) { error("set in lambda before") }
        var s: Any = bd; s.go { error("s init") }
        s = 1; s.go { error("s one") }
        while (s is Builder) { s.go { error("loop") }; s = 2 }
        for (i in 1..2) { s.go { error("loop 2") }; s = bd }
        s.go { error("after loop") }
        do { s = bd } while (i() > 1)
        s.go { error("after do") }
        try { s = bd; i() } catch (e: Exception) { s.go { error("in catch") } } finally { s.go { error("in finally") } }
        s.go { error("after try") }
        when (a) { is Builder -> a.go { error("when") }; is ImageView, is View -> a.go { error("when 2") }; !is String -> Unit; else -> a.go { error("when 3") } }
        when { a !is Builder -> a.go { error("not") }; else -> a.go { error("else is") } }
        if (a !is Builder) { a.go { error("neg") } } else a.go { error("neg else") }
        if (a !is Builder || i() > 1) a.go { error("or") } else a.go { error("or else") }
        if (a is Builder && i() > 1) a.go { error("and") } else a.go { error("and else") }
        if (!(a is Builder)) a.go { error("bang") } else a.go { error("bang else") }
        val isB = a is Builder; if (isB) a.go { error("bool val") }
        var isB2 = a is Builder; if (isB2) a.go { error("bool var") }
        if (a == bd) a.go { error("eq") }
        if (a === bd) a.go { error("identity") }
        if (bd == a) a.go { error("eq rev") }
        val al = a; if (al is Builder) a.go { error("alias") }
        val al2 = a; if (a is Builder) al2.go { error("alias 2") }
        (a as? Builder)?.let { a.go { error("as? let") } }
        val q = a as? Builder; if (q != null) a.go { error("as? null") }
        val r = n as? Builder ?: return; n.go { error("as? return") }; r.go { error("r") }
    }
    fun c(w: View, a: Any, n: Any?) {
        a as? Builder ?: return
        a.go { error("elvis stmt") }
        if (w !is ImageView) throw IllegalStateException()
        w.load(1f) { error("throw") }
        listOf(1).forEach { w.load(1f) { error("throw in lambda") } }
        object { val p = w.load(1f) { error("throw in object") } }
        fun l() = w.load(1f) { error("throw in local") }
        if (n is Builder?) n.go { error("nullable") }
        if (n is Builder?) n?.go { error("nullable safe") }
        n!!.go { error("nn") }
        if (n is List<*>) n.go { error("list") }
        if (n is List<*> && n[0] is Builder) n[0].go { error("list elem") }
        val e = n as List<Builder>; n.go { error("list cast") }; e.go { error("e") }
        val m: Any = img
        w.load(1) { error(m) }
        var k: Any = img
        w.load(1) { error(k) }
        k = "x"
        w.load(1) { error(k) }
        k = img
        w.load(1) { error(k) }
        var error: Any = Inv()
        w.load(1) { error("callee var init") }
        error = "x"
        w.load(1) { error("callee var reset") }
    }
    fun d(a: Any) { run { a as Builder }; a.go { error("run cast") } ; later { a as ImageView }; a.go { error("later cast") } }
    fun e(a: Any) { a.apply { this as Builder }.go { error("apply cast") }; a.go { error("after apply cast") } }
    fun f(a: Any) { if (a is Builder || a is ImageView) a.go { error("union") }; if (a is Builder || a is List<*>) return; a.go { error("neither") } }
    fun g(a: Any?) { if (a == null) a.go { error("null") } else a.go { error("not null") } }
    fun h(a: Any) { require(a is Builder); a.go { error("require") } }
    fun j(a: Any) { check(a is Builder) { a.go { error("in check") } }; a.go { error("check") } }
    fun k(a: Any) { assert(a is Builder); a.go { error("assert") } }
    fun l(a: Any) { try { a as Builder } catch (e: Exception) { }; a.go { error("try cast") } }
    fun m(a: Any) { while (true) { if (a is Builder) break }; a.go { error("break") } }
    fun n(a: Any) { do { a as Builder } while (i() > 1); a.go { error("do cast") } }
    fun o(a: Any) { while (i() > 1) { a as Builder }; a.go { error("while cast") } }
    fun p(a: Any) { for (x in 1..2) { a as Builder }; a.go { error("for cast") } }
    fun q(a: Any) { i() > 1 && a is Builder && run { a.go { error("in and") }; true }; a.go { error("after and") } }
    fun r(a: Any) { listOf(a).filterIsInstance<Builder>().go { error("fii") }; listOf(a as Builder).go { error("cast list") } }
    fun s(a: Any) = if (a is Builder) a else a.also { it.go { error("s also") } }
    fun <T> t(a: T) { if (a is Builder) a.gt { error("tparam") }; a.gt { error("tparam none") } }
    fun <T : View> u(a: T) { if (a is ImageView) a.load(1f) { error("tparam view") }; a.load(1f) { error("tparam v none") } }
    fun i() = 1
}
