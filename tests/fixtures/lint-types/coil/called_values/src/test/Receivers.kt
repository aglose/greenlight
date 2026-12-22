package test.vals

import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest.Builder

typealias Lo = ImageView.(Int, () -> Unit) -> Unit
typealias Plain = (ImageView, Int, () -> Unit) -> Unit
class Inv { operator fun ImageView.invoke(i: Int, b: () -> Unit) = Unit; operator fun invoke(v: ImageView, i: Int, b: () -> Unit) = Unit }
class NoInv
fun Builder.cfg(i: Int, b: () -> Unit) = Unit
fun Builder.far(b: () -> Unit) = Unit
class P1(val v: ImageView) { val ImageView.load: (Int, () -> Unit) -> Unit get() = { _, _ -> }; fun f() { v.load(1) { error("P1") }; with(v) { load(1) { error("P1 with") } } } }
class P2(val v: ImageView, val load: Lo) { fun f() { v.load(1) { error("P2") }; with(v) { load(1) { error("P2 with") } } } }
class P3(val v: ImageView, val load: Plain) { fun f() { v.load(1) { error("P3") }; load(v, 1) { error("P3 plain") } } }
class P4(val v: ImageView, val load: Inv) { fun f() { v.load(1) { error("P4") }; load(v, 1) { error("P4 plain") } } }
class P5(val v: ImageView, val load: NoInv) { fun f() { v.load(1) { error("P5") } } }
class P6(val v: ImageView) { fun f(load: Lo) { v.load(1) { error("P6") }; with(v) { load(1) { error("P6 with") } }; load(v, 1) { error("P6 plain") } } }
class P7(val v: ImageView) { fun f() { val load: Lo = { _, _ -> }; v.load(1) { error("P7") } } }
class P8(val v: ImageView) { fun f() { fun ImageView.load(i: Int, b: () -> Unit) = Unit; v.load(1) { error("P8") }; v.load("a") { error("P8 a") } } }
class P9(val v: ImageView) { fun f() { fun ImageView.show(i: Int, b: Builder.() -> Unit) = Unit; v.show(1) { error("P9") } } ; fun ImageView.show(i: Int, b: () -> Unit) = Unit; fun g() { v.show(1) { error("P9g") } } }
class Q1(val b: Builder) { val Builder.cfg: (Int, () -> Unit) -> Unit get() = { _, _ -> }; fun f() { b.cfg(1) { error("Q1") } } }
class Q2(val b: Builder, val cfg: Any.(Int, () -> Unit) -> Unit) { fun f() { b.cfg(1) { error("Q2") } } }
class Q3(val b: Any, val cfg: Any.(Int, Builder.() -> Unit) -> Unit) { fun f() { b.cfg(1) { error("Q3") } } }
class Q4(val b: Builder, val cfg: ((Int) -> Unit)?) { fun f() { b.cfg(1) { error("Q4") } } }
class Q5(val v: ImageView) { lateinit var load: Lo; var show: (() -> Unit) -> Unit = {}; fun f() { v.load(1) { error("Q5") }; load(v, 2) { error("Q5b") }; show { error("Q5c") } } }
class Q6(val v: ImageView) { inner class I { fun ImageView.load(i: Int, b: () -> Unit) = Unit; fun f() { v.load(1) { error("Q6") }; v.load(1f) { error("Q6f") } } } }
class Q7(val v: ImageView) { fun ImageView.load(i: Int, b: () -> Unit) = Unit; class I(val v: ImageView) { fun f() { v.load(1) { error("Q7") } } } ; companion object { fun ImageView.load(i: Long, b: () -> Unit) = Unit; fun ImageView.go(i: Long, b: Builder.() -> Unit) = Unit } }
class Q8(val v: ImageView) { fun ImageView.far(b: Builder.() -> Unit) = Unit; fun View.far(b: () -> Unit) = Unit; fun f() { v.far { error("Q8") } } }
interface HasExt { fun Builder.make(b: () -> Unit) = Unit; fun View.make(b: () -> Unit) = Unit; val Builder.mk: (() -> Unit) -> Unit get() = {}; val String.mk: (() -> Unit) -> Unit get() = {} }
class Q9(val b: Builder, val v: View) : HasExt { fun f() { b.make { error("Q9") }; v.make { error("Q9v") }; b.mk { error("Q9m") }; "".mk { error("Q9s") }; b.run { make { error("Q9r") } } } }
class R1(val b: Builder) { fun <T> T.far(b: () -> Unit) = Unit; fun f() { b.far { error("R1") } } }
class Hd(val b: Builder, val v: ImageView) { fun f(x: HasExt) = with(x) { b.make { error("Hd") }; v.make { error("Hdv") } } }
class Req(val v: ImageView) { fun a(x: Int, y: Int = 1, b: () -> Unit) = Unit; fun a(x: Int, b: Builder.() -> Unit) = Unit; fun a(b: Builder.() -> Unit, x: Int = 1, y: () -> Unit) = Unit
  fun f() { a(1) { error("Req1") }; a(1, 2) { error("Req2") }; a({ error("Req3a") }) { error("Req3") }; a(x = 1) { error("Req4") }; a(y = 2, x = 1) { error("Req5") }; a(b = { error("Req6") }) {} } }
class TwoRecv(val v: ImageView, val o: ImageView) { fun ImageView.go(b: () -> Unit) = Unit; fun View.load(x: String, b: () -> Unit) = Unit; fun f() { v.go { o.load(1) { error("Two") } }; (v as View).load("") { error("asV") }; v.load("") { error("vV") } } }
