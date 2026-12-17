package b
import a.*
fun Q.m(x: String) {}
fun P.m(x: String) {}
fun Q.lit(x: Int) {}
fun Q.nn(s: String?) {}
fun Q.ch(x: Char) {}
fun Q.fl(x: Double) {}
fun Q.lst(x: List<Int>) {}
fun Q.lst2(x: List<String>) {}
fun Q.k() {}
fun Q.sus() {}
fun Q.dep() {}
fun Q.hid() {}
fun Q.nul(x: Int?) {}
fun Q.dbl(x: Double) {}
fun Q.cb(f: () -> Unit) {}
fun Q.ref(f: (String) -> Int) {}
fun Q.pair(p: Pair<String, Int>) {}
fun Q.arr(a: Array<String>) {}
fun Q.opt(a: Int) {}
fun Q.prot() {}
fun Q.intl() {}
fun Q.gen(t: String) {}
fun Q.sam(r: Runnable) {}
fun Q.bx(x: Int?) {}
fun Q?.qn() {}
fun use(q: Q, p: P, qq: Q?) {
  q.m("s")
  p.m("s")
  q.lit(1)
  q.lit(1L)
  q.nn(null)
  q.nn("x")
  q.ch('c')
  q.fl(1.0)
  q.lst(listOf(1))
  q.lst(emptyList())
  q.lst2(listOf("a"))
  q.k()
  q.sus()
  q.dep()
  q.hid()
  q.nul(null)
  q.dbl(1.0)
  q.cb {}
  q.ref(String::length)
  q.pair("a" to 1)
  q.arr(arrayOf("a"))
  q.opt(1)
  q.prot()
  q.intl()
  q.gen("x")
  q.sam(Runnable {})
  q.sam {}
  q.bx(1)
  q.bx(null)
  qq?.nn("x")
  qq.nn("x")
  qq!!.nn("x")
  (q).nn("x")
  (qq ?: q).nn("x")
  listOf(q).first().nn("x")
}
