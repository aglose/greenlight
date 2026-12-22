package order
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.ui.text.TextStyle
import base.Other

class Box<T>(val style: T) { fun <R> map(f: (T) -> R) = Box(f(style)); val self get() = this }
fun locals(style: RemoteTextStyle) {
    class A { val style = Other(); fun f() = style.copy(fontFamily = null) }
    object { val style = Other(); fun f() = style.copy(fontFamily = null) }
    Box(Other()).run { style.copy(fontFamily = null) }
    Box(Other()).run { this.style.copy(fontFamily = null) }
    Box(style).map { Other() }.style.copy(fontFamily = null)
    Box(Other()).map { style }.style.copy(fontFamily = null)
    Box(style).self.self.style.copy(fontFamily = null)
}
fun locals2(other: Other) {
    val style = other
    class A(val style: RemoteTextStyle) { fun f() = style.copy(fontFamily = null) }
    Box(RemoteTextStyle()).apply { style.copy(fontFamily = null) }
    fun copy(fontFamily: RemoteFontFamily?) = 1
    RemoteTextStyle().run { copy(fontFamily = null) }
    RemoteTextStyle().run { this.copy(fontFamily = null) }
    fun RemoteTextStyle.merge(fontFamily: RemoteFontFamily?) = Other()
    RemoteTextStyle().merge(fontFamily = null)
    RemoteTextStyle().run { merge(fontFamily = null) }
}
class Self { val style: RemoteTextStyle = RemoteTextStyle(); fun f(style: Other) { style.copy(fontFamily = null); this.style.copy(fontFamily = null) }
    fun g() { val style = style.copy(fontFamily = null); val x = style.copy(fontFamily = null) }
    fun h() { style.copy(fontFamily = null); val style = Other(); style.copy(fontFamily = null) }
    fun i() { run { val style = Other(); style.copy(fontFamily = null) }; style.copy(fontFamily = null) }
    fun j() { for (style in listOf(Other())) style.copy(fontFamily = null); style.copy(fontFamily = null) }
    fun k() { try { } catch (style: Exception) { }; when (val style = Other()) { else -> style.copy(fontFamily = null) }; style.copy(fontFamily = null) }
    fun l(f: (Other) -> Unit = { style -> style.copy(fontFamily = null) }) {}
    fun m(style: Other = Other(), b: Any = style.copy(fontFamily = null)) {}
    var p = Other()
        get() { val style = field; return style.copy(fontFamily = null) }
        set(style) { style.copy(fontFamily = null) }
}
fun overloaded(a: Int) = RemoteTextStyle()
fun overloaded(a: String) = Other()
fun overloaded(a: Any, b: Int = 0) = Other()
fun <T> gen(a: T): T = a
fun <T> gen(a: List<T>): RemoteTextStyle = RemoteTextStyle()
fun calls(i: Int, a: Any, n: Int?) {
    overloaded(1).copy(fontFamily = null); overloaded("").copy(fontFamily = null); overloaded(a).copy(fontFamily = null)
    overloaded(1L).copy(fontFamily = null); overloaded(n!!).copy(fontFamily = null); overloaded(if (i > 1) 1 else 2).copy(fontFamily = null)
    gen(Other()).copy(fontFamily = null); gen(listOf(Other())).copy(fontFamily = null); gen(RemoteTextStyle()).copy(fontFamily = null)
    if (a is Int) overloaded(a).copy(fontFamily = null)
    if (a is String) overloaded(a).copy(fontFamily = null)
}
typealias TextStyle2 = TextStyle
typealias RemoteTextStyle2 = Other
fun aliased(a: RemoteTextStyle2, b: TextStyle2) { a.copy(fontFamily = null); b.copy(fontFamily = null); RemoteTextStyle2().copy(fontFamily = null) }
