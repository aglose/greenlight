package ctors
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.ui.text.TextStyle
val style = TextStyle()
val rstyle = RemoteTextStyle()
fun mk() = TextStyle()
open class B(a: Any?) { val rstyle = TextStyle(); constructor() : this(1) }
class K1 { val style = RemoteTextStyle(); constructor(a: Any?) {}; constructor() : this(style.copy(fontFamily = null)) }
class K2 { val style = RemoteTextStyle(); constructor(a: Int, b: Any? = style.copy(fontFamily = null)) {} }
class K3 : B { val style = RemoteTextStyle(); fun mk() = RemoteTextStyle(); constructor(a: Int) : super(style.copy(fontFamily = null)); constructor(a: String) : super(mk().copy(fontFamily = null)) ; constructor(a: Long) : super(run { style.copy(fontFamily = null) }) ; constructor(a: Char) : super(rstyle.copy(fontFamily = null)) }
class K4 : B(rstyle.copy(fontFamily = null))
class K5(style: Any = ctors.style, val z: Any = style) : B(ctors.style.copy(fontFamily = null)) { val style = RemoteTextStyle() }
class K6(val a: Any = style.copy(fontFamily = null)) { val style = RemoteTextStyle() }
class K7(val style: RemoteTextStyle = RemoteTextStyle(), val b: Any = style.copy(fontFamily = null))
class K8 { val style = RemoteTextStyle(); constructor(style: TextStyle, b: Any? = style.copy(fontFamily = null)) { style.copy(fontFamily = null); this.style.copy(fontFamily = null) } }
class K9 { val style = RemoteTextStyle(); inner class I(val a: Any? = style.copy(fontFamily = null)) : B(style.copy(fontFamily = null)) { val style = TextStyle() } ; class N(val a: Any? = style.copy(fontFamily = null)) : B(style.copy(fontFamily = null)) }
class K10 { val style = RemoteTextStyle(); companion object { val style = TextStyle() }; constructor(a: Any?) {}; constructor() : this(style.copy(fontFamily = null)) }
class K11(p: RemoteTextStyle) { val p = TextStyle(); val q = p.copy(fontFamily = null); init { p.copy(fontFamily = null); this.p.copy(fontFamily = null); run { p.copy(fontFamily = null) } }; fun f() = p.copy(fontFamily = null); val g get() = p.copy(fontFamily = null); val h by lazy { p.copy(fontFamily = null) } }
class K12(p: TextStyle) { val p = RemoteTextStyle(); val q = p.copy(fontFamily = null); init { p.copy(fontFamily = null); this.p.copy(fontFamily = null) }; fun f() = p.copy(fontFamily = null); val g get() = p.copy(fontFamily = null); val o = object { val x = p.copy(fontFamily = null); fun y() = p.copy(fontFamily = null) }; var s: Any? = p.copy(fontFamily = null); set(v) { p.copy(fontFamily = null) } }
enum class E1(val a: Any?) { A(style.copy(fontFamily = null)), B(A.style.copy(fontFamily = null)), C(1) { val x = style.copy(fontFamily = null); fun y() = mk().copy(fontFamily = null) }; val style = RemoteTextStyle(); fun mk() = RemoteTextStyle() }
fun local(widget: Any?) {
    class L(style: TextStyle, val z: Any? = style) {
        val rstyle = TextStyle()
        val style = RemoteTextStyle()
        constructor(q: Int) : this(ctors.style, rstyle.copy(fontFamily = null))
        constructor(q: Int, a: Any? = style.copy(fontFamily = null)) : this(q)
        fun f() { rstyle.copy(fontFamily = null); style.copy(fontFamily = null) }
    }
}
object Holder { val style = TextStyle(); fun mk() = RemoteTextStyle() }
fun outer(style: RemoteTextStyle) { Holder.run { style.copy(fontFamily = null) }; Holder.run { mk().copy(fontFamily = null) } }
