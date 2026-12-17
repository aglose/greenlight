package b
import a.*
fun Open.o() {}
fun L.n(x: String) {}
fun L.ov(a: String) {}
fun L.d(x: Int) {}
fun L.lam(f: (String) -> Unit) {}
fun L.nul(x: String?) {}
fun L.num(x: Number) {}
fun L.lng(x: Int) {}
fun L.two(a: Int, b: String) {}
fun E.e() {}
fun use(o: Open, w: Wrap, l: L, e: E, tv: android.widget.TextView, ctx: android.content.Context) {
  if (o is Sub2) o.o()
  w.l.n("a")
  w.get().n("b")
  w.l.self().n("c")
  l.n(x = "d")
  l.ov("e")
  l.d(1)
  l.d(1, 2)
  l.lam { s -> println(s) }
  l.lam { s: String -> println(s) }
  l.nul(null)
  l.num(1)
  l.lng(1)
  l.two(1, "x")
  l.two(b = "x", a = 1)
  e.e()
  E.A.e()
  val x = l.self()
  x.n("f")
  tv.context.getString(1)
}
class Impl : L by Wrap(object : L {
  override fun n(x: String) {}
  override fun ov(a: Any) {}
  override fun ov(a: String) {}
  override fun d(x: Int, y: Int) {}
  override fun lam(f: (String) -> Unit) {}
  override fun self(): L = this
  override fun nul(x: String?) {}
  override fun num(x: Number) {}
  override fun lng(x: Long) {}
  override fun two(a: Int, b: String) {}
}).l {
  fun inside() { this.n("g"); n("h") }
}
