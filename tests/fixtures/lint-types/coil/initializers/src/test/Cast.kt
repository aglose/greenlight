package p.cast
import android.graphics.Bitmap
import android.view.View
import android.widget.ImageView
import coil3.Image
import coil3.load
import coil3.request.ImageRequest
fun View.load(a: Any?, b: () -> Unit) {}
fun View.make(b: () -> Unit) {}
fun ImageView.make(b: ImageRequest.Builder.() -> Unit) {}
open class C1(var a: View, val b: View, open val c: View, d: View, var e: Any, val f: Any, g: Any, val v: ImageView, open val h: Any) {
  init {
    if (a is ImageView) a.make { error("var a") }
    if (b is ImageView) b.make { error("val b") }
    if (c is ImageView) c.make { error("open c") }
    if (d is ImageView) d.make { error("param d") }
    if (e is Image) v.load(1) { error(e) }
    if (f is Image) v.load(1) { error(f) }
    if (g is Image) v.load(1) { error(g) }
    if (h is Image) v.load(1) { error(h) }
    a = v
    a.make { error("assigned a") }
    e = ""
    v.load(1) { error(e) }
    this.a = View(v.context)
    a.make { error("reassigned a") }
  }
  val p1 = if (a is ImageView) a.make { error("p var a") } else Unit
  val p2 = if (b is ImageView) b.make { error("p val b") } else Unit
  val p3 = if (d is ImageView) d.make { error("p param d") } else Unit
  val p4 = v.load(1) { error(e) }
  val p5 by lazy { v.load(1) { if (e is Image) error(e) }; v.load(1) { if (f is Image) error(f) } }
  fun late() { if (a is ImageView) a.make { error("fun a") }; if (b is ImageView) b.make { error("fun b") } }
}
class C2(a: ImageView, val b: String, private val error: String, val load: (Int, () -> Unit) -> Unit, make: (ImageRequest.Builder.() -> Unit) -> Unit, val make2: (ImageRequest.Builder.() -> Unit) -> Unit) {
  init { a.load(1) { error("callable param") }; load(1) { error("own load") }; make { error("make param") }; make2 { error("make2 prop") }
    object : D2() { fun q() { make { error("make in object") }; make2 { error("make2 in object") } } }
    with(D2()) { make { error("make in with") }; make2 { error("make2 in with") } } }
  val z = with(D2()) { make { error("z make in with") }; make2 { error("z make2 in with") } }
}
open class D2 { fun make(b: () -> Unit) {}; fun make2(b: () -> Unit) {} }
class C3(val image: ImageView, val n: String?) : Base({ image.load(1) { error("super arg val") } }, with(D3()) { image.load(1) { error("super arg with") } }) {
  init { val image = ""; image.run { load(1) { error("local string") } }; if (n == null) image.length else image.length }
  val s = n?.let { image.load(1) { error(it) } } ?: image.load(1) { error("elvis") }
  inner class In { val image = ""; val q = image.load(1, { error("inner init") }) }
  companion object { val image = ""; val q = image.load(1, { error("companion init") }) }
}
fun String.load(a: Any?, b: () -> Unit) {}
open class Base(a: () -> Unit, b: Any?)
class D3 { val image = "" }
enum class En(val image: ImageView) { A(TODO()) { val q = image.load(1) { error("entry") } }, B(TODO()) { val image2 = ""; init { image.load(1) { error("entry init") } } }; val w = image.load(1) { error("enum") }; init { image.load(1) { error("enum init") } } }
