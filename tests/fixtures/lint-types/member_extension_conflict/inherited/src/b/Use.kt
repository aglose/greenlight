package b
import a.*
import android.widget.Button
import android.view.ViewGroup
fun I.m() {}
fun GI<String>.put(t: String) {}
fun Outer.Nested.nm(x: Int) {}
fun Ov.ov(s: String) {}
fun Button.getText(): CharSequence = ""
fun ViewGroup.MarginLayoutParams.resolveLayoutDirection(d: Int) {}
fun StringBuilder.append(s: String): StringBuilder = this
fun Any.hashCode(): Int = 1
fun use(x: X, c: C, d: D, co: CO, e: E, n: Outer.Nested, o2: Ov2, o: Ov, bt: Button, lp: ViewGroup.MarginLayoutParams, sb: StringBuilder, k: Int, any: Any) {
  x.put("a")
  c.m()
  d.m()
  co.m()
  e.m()
  n.nm(k)
  o2.ov("s")
  o.ov("s")
  bt.getText()
  lp.resolveLayoutDirection(k)
  sb.append("x")
  any.hashCode()
  x.hashCode()
}
