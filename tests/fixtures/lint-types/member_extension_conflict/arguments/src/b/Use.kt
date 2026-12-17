package b
import a.*
fun L.x(a: String) {}
fun L.lit(i: Int) {}
fun L.lit2(i: Long) {}
fun L.dbl(d: Double) {}
fun L.lam(f: () -> Unit) {}
fun L.va(vararg s: String) {}
fun L.dflt(a: Int, b: String) {}
fun L.nn(s: String?) {}
fun Box<String>.put(t: String) {}
fun <T, R> Box<T>.mapIt(f: (T) -> R): R = f(v)
fun use(l: L, l2: L?, bx: Box<String>, k: Int, kl: Long) {
  l.x("s")
  l.lit(1)
  l.lit(k)
  l.lit2(1)
  l.lit2(kl)
  l.dbl(1.0)
  l.lam { }
  l.va("a", "b")
  l.dflt(1, "x")
  l.nn("a")
  l2?.nn("a")
  l2!!.nn("a")
  (l as L).nn("a")
  bx.put("s")
  bx.mapIt { it.length }
  l.lit(k).also { }
  val f = l::nn
  l.apply { nn("q") }
}
