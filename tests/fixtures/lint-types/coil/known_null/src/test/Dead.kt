package test.dead2
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
fun <T> give(t: T, b: ImageRequest.Builder.(T) -> Unit) {}
fun String.load(a: Any?, b: () -> Unit) {}
fun a(v: ImageView, x: String?, b: ImageRequest.Builder) {
    if (x != null) { b.apply { error("dead after") } }
    v.load(1) { error(x!!) }
    give(x) { error(it!!) }
}
fun a2(v: ImageView, x: String?) {
    when (x) { null -> {}; else -> run { error("dead after") } }
    v.load(1) { error(x!!) }
    give(x) { error(it!!) }
}
fun a3(v: ImageView, x: String?) { if (x == null) { give(x) { error(it!!) }; with(x) { v.load(1) { error(this!!) } }; x.let { v.load(1) { error(it!!) } } } }
fun a4(v: ImageView) { val x = System.getProperty("a"); if (x == null) { give(x) { error(it) }; v.load(1) { error(x) }; v.load(1) { error(x!!) }; v.load(1) { error("a$x") } } }
fun a5(v: Any) { if (v !is ImageView) { run { error("dead after") } }; v.load(1) { error("smart cast by run") } }
fun a6(v: Any) { v as? ImageView ?: run { error("dead after") }; v.load(1) { error("smart cast by elvis run") } }
fun a7(v: ImageView, k: Boolean) { val x: Any = if (k) "" else run { error("x") }; x.load(1) { error("any") }; v.load(1) { error(x) } }
fun a8(v: ImageView, k: Boolean) { val x = if (k) "" else run { error("x") }; x.load(1) { error("string") }; val y = if (k) v else error(""); y.load(1) { error("view") }; val z = v.takeIf { k } ?: return; z.load(1) { error("takeIf") } }
fun a9(v: ImageView, k: Boolean) { return; v.load(1) { error("unreachable") } }
fun a10(v: ImageView): Any { error("before"); v.load(1) { error("unreachable after error") } }
fun a11(v: ImageView) { while (true) { v.load(1) { error("in loop") } }; v.load(1) { error("after an endless loop") } }
fun a12(v: ImageView) { v.load(1) { error("a"); error("b, unreachable") }; v.load(TODO()) { error("Nothing argument") }; error("x").load(1) { error("on Nothing") } }
fun a13(v: ImageView) { val x = null; x.load(1) { error("on null") }; val y = TODO(); y.load(1) { error("on Nothing") } }
fun a14(v: ImageView?) { if (v == null) { v.load(1) { error("v is null") }; v!!.load(1) { error("v is null!!") }; v?.load(1) { error("v is null?.") } } }
fun a15(v: ImageView?) { if (v != null) return; v.load(1) { error("v is null") } }
fun a16(b: ImageRequest.Builder?) { if (b == null) { b.apply { error("b is null") }; b?.apply { error("b is null") }; with(b) { error("with null") }; b.let { error("let null") } } }
