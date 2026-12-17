package b
import a.*
import c.*
import android.widget.Button
import kotlin.text.trim
fun I.m() {}
@Deprecated("x", level = DeprecationLevel.HIDDEN) fun I.h() {}
@Deprecated("x", level = DeprecationLevel.ERROR) fun I.dep() {}
fun I.two() {}
fun I.nl(x: String) {}
fun Button.hashCode(): Int = 1
fun Button.toString(): String = ""
fun Obj.om() {}
fun Base.sup() {}
class Sub : Base() { override fun sup() { super.sup() } }
fun use(i: I, bt: Button, any: Any, h: Holder, s: String) {
  i.h()
  i.dep()
  i.pv()
  i.two()
  i.nl("s")
  bt.hashCode()
  bt.toString()
  Obj.om()
  if (any is I) any.m()
  h.i?.m()
  h.i!!.m()
  i.m(); i.m()
  i
    .m()
}
