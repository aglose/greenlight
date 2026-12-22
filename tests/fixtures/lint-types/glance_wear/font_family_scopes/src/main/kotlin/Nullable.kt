package nullable
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import base.Other

open class Mine { fun copy(fontFamily: RemoteFontFamily?) = this; fun merge(fontFamily: RemoteFontFamily?) = this }
class Screen : Mine() {
    fun RemoteTextStyle?.f() = merge(fontFamily = null)
    fun RemoteTextStyle?.g() { if (this != null) copy(fontFamily = null) }
    fun RemoteTextStyle?.g2() { if (this == null) return; copy(fontFamily = null); run { merge(fontFamily = null) } }
    fun RemoteTextStyle?.g3() { this ?: return; copy(fontFamily = null) }
    fun h(s: RemoteTextStyle?) {
        with(s) { copy(fontFamily = null) }
        s.run { copy(fontFamily = null) }
        s.apply { merge(fontFamily = null) }
        s?.run { copy(fontFamily = null) }
        s?.apply { merge(fontFamily = null) }
        val t = s ?: return
        with(s) { copy(fontFamily = null) }
        s.run { copy(fontFamily = null) }
    }
    fun i(s: RemoteTextStyle?) { if (s != null) with(s) { copy(fontFamily = null) } }
    fun j(m: Map<String, RemoteTextStyle>) { m["a"].run { copy(fontFamily = null) }; with(m["a"]) { copy(fontFamily = null) }; m.values.firstOrNull().apply { copy(fontFamily = null) } }
    fun <T : RemoteTextStyle?> T.k() { copy(fontFamily = null) }
}
fun RemoteTextStyle?.top() = copy(fontFamily = null)
fun Mine.outer(s: RemoteTextStyle?) { with(s) { copy(fontFamily = null) } }
fun Any.any() { if (this is RemoteTextStyle) { copy(fontFamily = null); this.copy(fontFamily = null) } }
fun Mine.any(a: Any) { with(a) { if (this is RemoteTextStyle) copy(fontFamily = null); copy(fontFamily = null) } }
fun Any.when1() = when (this) { is RemoteTextStyle -> copy(fontFamily = null); is Mine -> copy(fontFamily = null); else -> null }
fun RemoteTextStyle?.copy(fontFamily: RemoteFontFamily?) = Other()
