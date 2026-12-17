package b
import a.*
import a.Holder.inObj
fun L.amb(a: String) {}
fun L.dflt(a: String) {}
suspend fun L.sus(a: String) {}
fun L.sus2(a: String) {}
fun LL.ta(a: String) {}
fun Box<Int>.size2(): Int = 1
fun Box<Int>.put(t: String) {}
fun use(l: L, b: Box<String>, tv: android.widget.TextView) {
  l.amb("x")
  l.dflt("x")
  l.sus("x")
  l.ta("x")
  l.inObj("x")
  b.size2()
  b.put("x")
  fun L.loc(a: String) {}
  l.loc("x")
  l.lst().map { it.ta("y") }
  tv.setText(text = "z")
  l.sus2("w")
}
suspend fun inSuspend(l: L) {
  l.sus("x")
  l.sus2("x")
}
fun android.widget.TextView.setText(text: CharSequence) {}
