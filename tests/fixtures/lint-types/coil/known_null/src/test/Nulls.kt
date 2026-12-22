package test.nulls
import android.widget.ImageView
import coil3.load
fun a(v: ImageView, x: Any?, s: String?, m: Map<String, Any>) {
    if (x == null) v.load(1) { error(x!!) }
    if (x == null) v.load(1) { error(x) }
    if (s == null) v.load(1) { error(s!!) }
    if (s == null) v.load(1) { error(message = s!!) }
    val e = m["a"]
    if (e != null) v.load(1) { error(e) } else v.load(1) { error(e!!) }
    if (s != null) return
    v.load(1) { error(s!!) }
    v.load(1) { error(s ?: "x") }
    v.load(1) { error((s as String)) }
}
fun b(v: ImageView, s: String?) { s ?: return; v.load(1) { error(s) }; v.load(1) { error(s!!) } }
fun c(v: ImageView, s: Nothing?) { v.load(1) { error(s!!) } ; val n = null; v.load(1) { error(n!!) } }
fun d(v: ImageView, f: (Int, Int) -> Unit) { listOf("").forEach { _ -> v.load(1) { error(`_`) } } }
open class Gen<T> { fun <T : Number> error(message: T) {}; fun <T> load(a: Int, b: (T) -> Unit) {} }
class Gs : Gen<String>() { fun f(v: ImageView, i: Int) { v.load(1) { error(i) }; v.load(1) { error("x") } } }
open class Gen2<T> { fun error(message: T) {} }
class G2 : Gen2<String>() { fun f(v: ImageView, i: Any) { v.load(1) { error(i) }; v.load(1) { error("x") } } }
class G3 : Gen2<Int>() { fun f(v: ImageView, i: Any) { v.load(1) { error(i) }; v.load(1) { error("x") } } }
