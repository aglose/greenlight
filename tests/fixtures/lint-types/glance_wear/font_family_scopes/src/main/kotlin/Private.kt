package priv
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import base.Other

val shared = Other()
val other = RemoteTextStyle()
open class P {
    private val shared = RemoteTextStyle()
    private val other = Other()
    private fun make() = RemoteTextStyle()
    private fun RemoteTextStyle(fontFamily: RemoteFontFamily?) = Other()
    private fun RemoteTextStyle.copy(fontFamily: RemoteFontFamily?) = Other()
    class N : P() { fun f() { shared.copy(fontFamily = null); other.copy(fontFamily = null) } }
}
fun make() = Other()
class Q : P() {
    fun f() { shared.copy(fontFamily = null); other.copy(fontFamily = null); make().copy(fontFamily = null); RemoteTextStyle(fontFamily = null) }
}
fun P.g() { shared.copy(fontFamily = null); make().copy(fontFamily = null) }
fun h(p: P) = with(p) { shared.copy(fontFamily = null); other.copy(fontFamily = null) }
private class Cond(private val s: RemoteTextStyle?) { fun f() = s?.copy(fontFamily = null) }
val P.shared get() = Other()
fun i(p: P) = p.shared.copy(fontFamily = null)
class Prot { protected val s = RemoteTextStyle() }
