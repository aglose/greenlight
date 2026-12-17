package b
import a.*
fun I.m() {}
fun GI<String>.put(t: String) {}
fun use(i2: Impl2, b: Both, g: GImpl, g2: GImpl2, kk: KK, k: K, gi: GI<String>) {
  i2.m()
  b.m()
  g.put("a")
  g2.put("a")
  kk.m()
  k.m()
  gi.put("x")
}
