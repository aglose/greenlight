package test.named
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
class V1 { fun error(vararg message: Int) {}; fun f(v: ImageView, a: IntArray, i: Int, s: String, t: Array<String>) { v.load(1) { error(message = a) }; v.load(1) { error(message = i) }; v.load(1) { error(message = s) }; v.load(1) { error(a) }; v.load(1) { error(message = t) }; v.load(1) { error(message = intArrayOf(1)) } } }
class V2 { fun error(vararg message: String) {}; fun f(v: ImageView, a: IntArray, s: String, t: Array<String>, o: Array<out String>, x: Array<Any>) { v.load(1) { error(message = a) }; v.load(1) { error(message = s) }; v.load(1) { error(message = t) }; v.load(1) { error(message = o) }; v.load(1) { error(message = x) }; v.load(1) { error(t) }; v.load(1) { error(message = arrayOf("")) } } }
class V3 { fun <T> error(vararg message: T) {}; fun f(v: ImageView, a: IntArray, t: Array<String>) { v.load(1) { error(message = a) }; v.load(1) { error(message = t) } } }
class V4 { fun f(v: ImageView, k: Boolean) { val x = if (k) null
  v.load(1) { error(x!!) }
  v.load(1) { error(x) }
  val y = if (k) 1
  v.load(1) { error(y!!) }; v.load(1) { error(y) }
  val z = when { k -> 1 }
  v.load(1) { error(z) }
  val w = if (k) "" else { }
  v.load(1) { error(w) }
  val u = while (k) { }
  val q = try { 1 } finally { }
  v.load(1) { error(q) }
  var a1 = 1; val r = (a1 = 2)
  v.load(1) { error(if (k) "a") }; v.load(1) { error(when { k -> "a" }) }; v.load(1) { error(when (k) { true -> "a"; false -> "b" }) }
} }
class V5 { fun error(message: String, vararg rest: Any) {}; fun f(v: ImageView) { v.load(1) { error(1) }; v.load(1) { error("") } } }
class V6 { fun error(vararg rest: Any, message: String) {}; fun f(v: ImageView) { v.load(1) { error(1) }; v.load(1) { error(message = "") } } }
class V7 { fun error(x: Int = 0, message: String = "") {}; fun f(v: ImageView) { v.load(1) { error("a") }; v.load(1) { error(message = "") }; v.load(1) { error(x = 1) }; v.load(1) { error(1) } } }
class V8 { fun error(x: Int = 0, message: () -> String) {}; fun f(v: ImageView) { v.load(1) { error("a") }; v.load(1) { error(1) }; v.load(1) { error { "" } } } }
class V9 { suspend fun error(message: String) {}; fun f(v: ImageView) { v.load(1) { error("a") }; v.load(1) { error(1) } } }
class Va { infix fun error(message: String) {}; operator fun invoke(message: String) {}; fun f(v: ImageView) { v.load(1) { this@Va("a") }; v.load(1) { this@Va.error("") }; v.load(1) { error(1) } } }
abstract class Vb { abstract fun error(message: String); fun f(v: ImageView) { v.load(1) { error("a") }; v.load(1) { error(1) } } }
class Vc { @Deprecated("", level = DeprecationLevel.HIDDEN) fun error(message: String) {}; fun f(v: ImageView) { v.load(1) { error("a") } } }
class Vd { @Deprecated("", level = DeprecationLevel.ERROR) fun error(message: String) {}; fun f(v: ImageView) { v.load(1) { error("a") } } }
class Ve { @JvmName("x") fun error(message: String) {}; @JvmSynthetic fun error(x: Long) {}; fun f(v: ImageView) { v.load(1) { error("a") }; v.load(1) { error(1L) }; v.load(1) { error(1) }; v.load(1) { error(1f) } } }
