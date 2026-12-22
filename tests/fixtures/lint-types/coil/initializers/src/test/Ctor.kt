package p.ctor
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
fun String.load(a: Any?, b: () -> Unit) {}
class I1(val a: ImageView, b: ImageView, c: String) {
  init {
    class L { val a = ""; val b = ""; val c: ImageView get() = TODO(); fun u() { a.load(1) { error("i1 a") }; b.load(1) { error("i1 b") }; c.load(1) { error("i1 c") } }
      init { a.load(1) { error("i1 init a") }; b.load(1) { error("i1 init b") }; c.load(1) { error("i1 init c") } }
      val z = a.load(1) { error("i1 val a") } }
    val d: ImageView = a
    class M { val d = ""; fun u() { d.load(1) { error("i1 d") } }; val e = d.load(1) { error("i1 val d") } }
    object : Any() { val a = ""; val b = ""; val c: ImageView get() = TODO(); val d = ""; fun u() { a.load(1) { error("i1o a") }; b.load(1) { error("i1o b") }; c.load(1) { error("i1o c") }; d.load(1) { error("i1o d") } } }
    a.apply { "".apply { b.load(1) { error("i1 direct b") } } }
    with(D()) { a.load(1) { error("i1 with a") }; b.load(1) { error("i1 with b") }; c.load(1) { error("i1 with c") }; d.load(1) { error("i1 with d") } }
  }
  val p = object { val a = ""; val b = ""; val c: ImageView get() = TODO(); fun u() { a.load(1) { error("p a") }; b.load(1) { error("p b") }; c.load(1) { error("p c") } } }
  val q = with(D()) { a.load(1) { error("q with a") }; b.load(1) { error("q with b") }; c.load(1) { error("q with c") } }
  val r by lazy { with(D()) { a.load(1) { error("r with a") }; b.load(1) { error("r with b") }; c.load(1) { error("r with c") } } }
}
class D { val a = ""; val b = ""; val c: ImageView get() = TODO(); val d = "" }
class I2(b: ImageView, c: String) { constructor(a: ImageView, b: ImageView, c: String) : this(b, c) {
    class L { val a = ""; val b = ""; val c: ImageView get() = TODO(); fun u() { a.load(1) { error("i2 a") }; b.load(1) { error("i2 b") }; c.load(1) { error("i2 c") } } }
    with(D()) { a.load(1) { error("i2 with a") }; b.load(1) { error("i2 with b") }; c.load(1) { error("i2 with c") } } } }
fun i3(a: ImageView, c: String) { val b = a
    class L { val a = ""; val b = ""; val c: ImageView get() = TODO(); fun u() { a.load(1) { error("i3 a") }; b.load(1) { error("i3 b") }; c.load(1) { error("i3 c") } } }
    with(D()) { a.load(1) { error("i3 with a") }; b.load(1) { error("i3 with b") }; c.load(1) { error("i3 with c") } } }
class I4(a: ImageView, c: String) : ArrayList<Any>(listOf(object { val a = ""; val c: ImageView get() = TODO(); fun u() { a.load(1) { error("i4 a") }; c.load(1) { error("i4 c") } } }, with(D()) { a.load(1) { error("i4 with a") }; c.load(1) { error("i4 with c") } }))
