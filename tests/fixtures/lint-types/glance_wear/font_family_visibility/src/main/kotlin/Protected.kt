package vis
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.ui.text.TextStyle
open class P {
    protected val shared = RemoteTextStyle()
    protected fun mk() = RemoteTextStyle()
    protected fun merge(fontFamily: Any?) = 1
    protected open val op = RemoteTextStyle()
    internal val int = RemoteTextStyle()
    protected companion object { val comp = RemoteTextStyle() }
    fun f(o: P) { o.shared.copy(fontFamily = null); shared.copy(fontFamily = null) }
}
val P.shared: TextStyle get() = TextStyle()
fun P.mk() = TextStyle()
val P.op: TextStyle get() = TextStyle()
val P.int: TextStyle get() = TextStyle()
fun v1(p: P) { p.shared.copy(fontFamily = null); p.mk().copy(fontFamily = null); p.op.copy(fontFamily = null); p.int.copy(fontFamily = null) }
fun P.v2() { shared.copy(fontFamily = null); mk().copy(fontFamily = null); op.copy(fontFamily = null); this.shared.copy(fontFamily = null) }
fun v3(p: P) = with(p) { shared.copy(fontFamily = null); mk().copy(fontFamily = null); op.copy(fontFamily = null) }
class Q : P() { fun v4(q: P, r: Q) { shared.copy(fontFamily = null); q.shared.copy(fontFamily = null); r.shared.copy(fontFamily = null); op.copy(fontFamily = null); mk().copy(fontFamily = null); object : Any() { val z = shared.copy(fontFamily = null) } } ; fun P.v5() = shared.copy(fontFamily = null); inner class I { fun g() = shared.copy(fontFamily = null) } ; class N { fun g(q: Q) = q.shared.copy(fontFamily = null); fun h(p: P) = p.shared.copy(fontFamily = null) } }
class Q2 : P() { override val op = RemoteTextStyle(); fun f() = op.copy(fontFamily = null) }
fun v6(q: Q2) = q.op.copy(fontFamily = null)
class Q3 : P() { public override val op = RemoteTextStyle() }
fun v7(q: Q3) = q.op.copy(fontFamily = null)
fun RemoteTextStyle.v8(p: P) = p.run { merge(fontFamily = null) }
fun v9(p: P, s: RemoteTextStyle) = s.run { p.apply { merge(fontFamily = null) } }
class O(val style: RemoteTextStyle) { fun v10(p: P) = with(p) { shared.copy(fontFamily = null) } }
