package b
import a.*
fun GBase<String>.plain(x: Int) {}
fun GBase<String>.gen(t: String) {}
fun GBase<String>.ret(): String? = null
fun useGen(y: GY, z: GZ, g: GBase<String>, k: Int) {
  y.plain(k)
  y.gen("s")
  y.ret()
  z.plain(k)
  z.gen("s")
  g.plain(k)
  g.gen("s")
}
fun GIface<String>.take(t: String) {}
fun useGen2(w: GW, m: GMid2, a: GImplA, b: GImplB) {
  w.gen("s")
  w.plain(1)
  m.gen("s")
  a.take("s")
  b.take("s")
}
