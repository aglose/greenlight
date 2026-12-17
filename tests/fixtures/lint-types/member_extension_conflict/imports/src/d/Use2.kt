package d
import a.Lib
import a.Host
import c.n
@Suppress("MemberExtensionConflict")
fun sup1(l: Lib) { l.n("x") }
@android.annotation.SuppressLint("MemberExtensionConflict")
fun sup2(l: Lib) { l.n("x") }
fun sup3(l: Lib) {
  //noinspection MemberExtensionConflict
  l.n("x")
}
fun nosup(l: Lib, h: Host) {
  l.n("x")
  h.n("y")
  with(h) { l.n("z") }
}
