package test
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
fun String.load(a: Any?, b: () -> Unit) {}
interface Names { val ImageView.a: String get() = ""; val a: ImageView; val View.b: String get() = ""; val String.c: String get() = ""
  fun ImageView.go(b: () -> Unit) {}; fun go(b: ImageRequest.Builder.() -> Unit) {}; fun String.no(b: () -> Unit) {}; fun no(b: ImageRequest.Builder.() -> Unit) {} }
abstract class Uses(val b: ImageView, val c: ImageView) : Names {
  fun plain() { a.load(1) { error("own a") }; b.load(1) { error("own b") }; go { error("own go") } }
  fun ImageView.ext() { a.load(1) { error("extension a") }; b.load(1) { error("extension b") }; c.load(1) { error("c of strings") }; go { error("extension go") }; no { error("no of strings") } }
  fun scoped(v: ImageView, s: String) { with(v) { a.load(1) { error("with a") }; b.load(1) { error("with b") }; go { error("with go") }; this@Uses.go { error("labeled go") }; this@Uses.b.load(1) { error("labeled b") } }
    s.apply { a.load(1) { error("string a") }; c.load(1) { error("string c") }; no { error("string no") } }
    val a = v; with(v) { a.load(1) { error("local a") } } }
  inner class In(val b: ImageView) { fun u(v: ImageView) { with(v) { b.load(1) { error("inner b") } }; b.load(1) { error("inner own b") }; a.load(1) { error("inner a") } } }
}
enum class Kind(private val image: ImageView, val shown: ImageView) {
  A(TODO(), TODO()) { override fun u() { image.load(1) { error("private of the enum") }; shown.load(1) { error("public of the enum") }; hidden { error("private function of the enum") }; open { error("function of the enum") } } };
  abstract fun u()
  private fun hidden(b: ImageRequest.Builder.() -> Unit) {}
  protected fun open(b: ImageRequest.Builder.() -> Unit) {}
}
val image: String = ""
fun hidden(b: () -> Unit) {}
open class Sup(private val image: ImageView) {
  private fun hidden(b: ImageRequest.Builder.() -> Unit) {}
  fun u() { image.load(1) { error("own private") }; hidden { error("own private function") }; val o = object : Sup(image) { fun q() { image.load(1) { error("private of both") }; hidden { error("private function of both") } } } }
  class Nested(v: ImageView) : Sup(v) { fun q() { image.load(1) { error("private of the superclass around") }; hidden { error("private function of the superclass around") }; (this as Sup).image.load(1) { error("cast") } } }
  inner class In(v: ImageView) : Sup(v) { fun q() { image.load(1) { error("inner private") }; hidden { error("inner private function") } } }
}
