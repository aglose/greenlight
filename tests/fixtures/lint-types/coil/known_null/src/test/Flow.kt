package test.flow
import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
interface Sink { fun error(message: String) }
fun <T> T.go(b: () -> Unit) {}
fun m1(x: Any, v: ImageView) {
    if (x is String) { v.load(1) { error(x) } } else v.load(1) { error(x) }
    if (x is coil3.Image) return
    v.load(1) { error(x) }
}
fun m2(x: Any, v: ImageView) { when (x) { is coil3.Image -> v.load(1) { error(x) }; is String -> v.load(1) { error(x) }; is Function1<*, *> -> v.load(1) { error(x) }; else -> v.load(1) { error(x) } } }
fun m3(x: Any, v: ImageView) { var y: Any = x; if (y is coil3.Image) { v.load(1) { error(y) }; y = ""; v.load(1) { error(y) } } }
fun m4(x: Any, v: ImageView) { val y = x; if (x is coil3.Image) v.load(1) { error(y) } }
fun m5(x: Any, v: ImageView) { val i = x as? coil3.Image; if (i != null) v.load(1) { error(x) } }
fun m6(x: Any, v: ImageView) { val b = x is coil3.Image; if (b) v.load(1) { error(x) }; if (!b) v.load(1) { error(x) } }
fun m7(x: Any, y: coil3.Image, v: ImageView) { if (x === y) v.load(1) { error(x) }; if (x == y) v.load(1) { error(x) } }
fun m8(x: Any, v: ImageView) { (x as coil3.Image).size; v.load(1) { error(x) } }
fun m9(x: Any, v: ImageView) { run { x as coil3.Image }; v.load(1) { error(x) } }
fun isImage(x: Any): Boolean { kotlin.contracts.contract { returns(true) implies (x is coil3.Image) }; return x is coil3.Image }
fun m10(x: Any, v: ImageView) { if (isImage(x)) v.load(1) { error(x) }; require(x is coil3.Image); v.load(1) { error(x) } }
fun m11(x: Any?, v: ImageView) { requireNotNull(x as? coil3.Image); v.load(1) { error(x!!) } }
fun m12(x: Any, v: ImageView) { try { x as coil3.Image } catch (e: Exception) { v.load(1) { error(x) }; return }; v.load(1) { error(x) } }
fun m13(xs: List<Any>, v: ImageView) { for (x in xs) { if (x !is coil3.Image) continue; v.load(1) { error(x) } }; xs.filterIsInstance<coil3.Image>().forEach { v.load(1) { error(it) } }; xs.first().let { if (it is coil3.Image) v.load(1) { error(it) } } }
class M(val x: Any, var y: Any) { fun f(v: ImageView) { if (x is coil3.Image) v.load(1) { error(x) }; if (y is coil3.Image) v.load(1) { error(y) }; if (this.x is coil3.Image) v.load(1) { error(this.x) } }
   fun g(v: ImageView, o: M) { if (o.x is coil3.Image) v.load(1) { error(o.x) }; if (o.x is coil3.Image) v.load(1) { error(x) } } }
fun r1(v: View) { if (v is ImageView) v.load(1) { error("r1") }; (v as ImageView).load(1) { error("r1") }; v.load(1) { error("r1") } }
fun View.r2() { if (this is ImageView) load(1) { error("r2") }; if (this !is ImageView) return; load(1) { error("r2") } }
fun Any.r3(v: ImageView) { if (this is Sink) v.load(1) { error("r3") }; v.load(1) { error("r3") }; this as Sink; v.load(1) { error("r3") } }
fun r4(b: Any, c: Context) { with(b) { if (this is Sink) ImageRequest.Builder(c).apply { error("r4") } }; with(b) { this as Sink; ImageRequest.Builder(c).apply { error("r4") } }; with(b) { ImageRequest.Builder(c).apply { error("r4") } } }
open class R5 { fun f(v: ImageView) { if (this is Sink) v.load(1) { error("r5") }; v.load(1) { error("r5") } } }
fun r6(x: Any) { if (x is ImageRequest.Builder) x.go { error("r6") }; if (x is ImageRequest.Builder?) x.go { error("r6") }; x.go { error("r6") } }
fun r7(x: ImageRequest.Builder?) { x?.go { error("r7") }; x!!.go { error("r7") }; x.go { error("r7") } }
fun r8(x: Any) { x as ImageRequest.Builder; x.go { error("r8") }; fun l() { x.go { error("r8") } }; run { x.go { error("r8") } } }
fun r9(k: Boolean, c: Context) { val x = if (k) ImageRequest.Builder(c) else ""; x.go { error("r9") }; val y = if (k) ImageRequest.Builder(c) else null; y.go { error("r9") }; val z = when { k -> ImageRequest.Builder(c); else -> ImageRequest.Builder(c).data(1) }; z.go { error("r9") } }
fun r10(xs: List<ImageRequest.Builder>, m: Map<ImageRequest.Builder, Int>) { xs.go { error("r10") }; xs.first().go { error("r10") }; xs.map { it.build() }.go { error("r10") }; m.keys.go { error("r10") }; m.values.go { error("r10") }; xs.map { it.toString() }.go { error("r10") }; xs.withIndex().go { error("r10") }; xs.associateBy { 1 }.go { error("r10") }; xs[0].go { error("r10") }; xs.size.go { error("r10") }; xs.toTypedArray().go { error("r10") } }
fun <T : ImageRequest.Builder> r11(x: T) { x.go { error("r11") }; x.apply { error("r11") } }
fun <T : ImageView> r12(x: T) { x.load(1) { error("r12") } }
fun <T> r13(x: T) where T : ImageView, T : Runnable { x.load(1) { error("r13") } }
