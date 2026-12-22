package test.over
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
open class P { open fun f(x: () -> Unit) {}; open fun g(x: ImageRequest.Builder.() -> Unit) {}; open fun h(x: Any) {}; fun k(x: ImageRequest.Builder.() -> Unit, y: Int = 0) {}; open fun m(x: ImageRequest.Builder, y: () -> Unit) {} }
class Q : P() { fun f(x: ImageRequest.Builder.() -> Unit) {}; fun g(x: () -> Unit) {}; fun h(x: ImageRequest.Builder.() -> Unit) {}; fun k(x: () -> Unit) {}; fun m(x: Any, y: () -> Unit) {}
  fun u(b: ImageRequest.Builder) { f { error("f") }; g { error("g") }; h { error("h") }; k { error("k") }; m(b) { error("m") }; m("") { error("m") } } }
class Q2 : P() { override fun f(x: () -> Unit) {}; override fun g(x: ImageRequest.Builder.() -> Unit) {}
  fun u() { f { error("f") }; g { error("g") }; super.g { error("super g") }; super.f { error("super f") } } }
open class G<T> { open fun f(x: T.() -> Unit) {}; open fun g(x: (T) -> Unit) {}; open fun h(x: () -> T) {} }
class H : G<ImageRequest.Builder>() { fun u() { f { error("f") }; g { error("g") }; h { error("h") } } }
class I : G<ImageRequest.Builder>() { override fun f(x: ImageRequest.Builder.() -> Unit) {}; override fun g(x: (ImageRequest.Builder) -> Unit) {}; override fun h(x: () -> ImageRequest.Builder) {}; fun u() { f { error("f") }; g { error("g") }; h { error("h") } } }
fun u2(g: G<ImageRequest.Builder>, h: H, i: I) { g.f { error("g.f") }; h.f { error("h.f") }; i.f { error("i.f") }; h.h { error("h.h") }; i.h { error("i.h") } }
fun t(x: ImageRequest.Builder.() -> Unit) {}
fun t(x: () -> Unit, y: Int = 0) {}
fun t2(x: ImageRequest.Builder.() -> Unit) {}
fun t2(x: (Int, Int) -> Unit) {}
fun t3(x: (ImageRequest.Builder) -> Unit) {}
fun t3(x: ImageView.(ImageRequest.Builder) -> Unit) {}
fun t4(x: suspend ImageRequest.Builder.() -> Unit) {}
fun t4(x: () -> Unit) {}
fun t5(x: Runnable) {}
fun t5(x: ImageRequest.Builder.() -> Unit) {}
fun t6(x: Any?) {}
fun t6(x: ImageRequest.Builder.() -> Unit) {}
fun <T> t7(x: T) {}
fun t7(x: ImageRequest.Builder.() -> Unit) {}
fun t8(vararg x: ImageRequest.Builder.() -> Unit) {}
fun t8(x: () -> Unit) {}
fun View.t9(x: () -> Unit) {}
fun ImageView.t9(x: ImageRequest.Builder.() -> Unit) {}
fun u3(v: ImageView, w: View) { t { error("t") }; t2 { error("t2") }; t2 { a, b -> error("t2") }; t3 { error("t3") }; t3 { b -> error("t3") }; t4 { error("t4") }; t5 { error("t5") }; t6 { error("t6") }; t7 { error("t7") }; t8 { error("t8") }; v.t9 { error("t9") }; w.t9 { error("t9") }; t(x = { error("t x") }); t({ error("t") }, 1); v.apply { t9 { error("t9") } }; w.apply { v.apply { t9 { error("t9") } } }; v.apply { w.apply { t9 { error("t9") } } } }
interface A1 { fun z(x: ImageRequest.Builder.() -> Unit) {} }
interface A2 { fun z(x: () -> Unit) {} }
class A3 : A1, A2 { fun u() { z { error("z") } } }
class A4 : A1 { val z: (() -> Unit) -> Unit = {}; fun u() { z { error("z") } } }
class A5 : A2 { fun u(v: ImageRequest.Builder) { v.z { error("z") }; z { error("z") } }; fun ImageRequest.Builder.z(x: () -> Unit) {} }
abstract class A6 : A2 { override fun z(x: () -> Unit) {}; fun u() { z { error("z") } } }
class A7(a: A1) : A1 by a { fun u() { z { error("z") } } }
fun ImageView.load(url: String, b: () -> Unit) {}
fun ImageView.load(url: Int, b: (Int) -> Unit) {}
fun u4(v: ImageView) { v.load("") { error("own load") }; v.load(1) { error("own load int") }; v.load(1.0) { error("coil's") }; v.load(null) { error("coil's null") } }
