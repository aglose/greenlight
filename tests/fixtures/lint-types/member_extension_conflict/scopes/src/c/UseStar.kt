package c
import a.*
import b.*
fun useStar(l: L, o: Open, g: G<String>) {
  l.m()
  l.n("x")
  o.o()
  g.g("s")
  with(l) { m() }
  l.run { m() }
}
class Impl : L {
  override fun m() {}
  override fun n(x: String) {}
  override val p: Int get() = 0
  override fun d(x: Int) {}
  fun f() { m(); n("x"); val z = p; this.m(); n("a".trim()) }
}
