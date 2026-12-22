package objpkg
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import objlib.style
import objlib.fourth
import objlib.En.fifth
import objlib.sixth
fun u() { style.copy(fontFamily = null); other.copy(fontFamily = null); third.copy(fontFamily = null); fourth.copy(fontFamily = null); fifth.copy(fontFamily = null); sixth.copy(fontFamily = null); fourth2.copy(fontFamily = null); fourth3.copy(fontFamily = null) }
class K1 { object other { fun copy(fontFamily: Any?) = 1 }; companion object { val other = RemoteTextStyle() }; fun f() = other.copy(fontFamily = null) }
class K2 { object other { fun copy(fontFamily: Any?) = 1 }; val other = RemoteTextStyle(); fun f() = other.copy(fontFamily = null); class N { fun f() = other.copy(fontFamily = null) } }
class K3 { companion object { object other { fun copy(fontFamily: Any?) = 1 } }; fun f() = other.copy(fontFamily = null) }
class K4 { companion object other { fun copy(fontFamily: Any?) = 1; fun g() = copy(fontFamily = null) }; fun f() = other.copy(fontFamily = null); fun h() = copy(fontFamily = null) }
class K5 { companion object { val style = RemoteTextStyle() }; class N { fun f() = style.copy(fontFamily = null) }; object O { val style = 1; fun f() = style.hashCode() } }
open class K6 { object style { fun copy(fontFamily: Any?) = 1 }; class RemoteTextStyle(val fontFamily: Any?) { companion object { fun copy(fontFamily: Any?) = 1 } } }
class K7 : K6() { fun f() = style.copy(fontFamily = null); fun g() = RemoteTextStyle(fontFamily = null); fun h() = RemoteTextStyle.copy(fontFamily = null); val s: RemoteTextStyle? = null; companion object { fun g() = RemoteTextStyle(fontFamily = null) } ; class N { fun g() = RemoteTextStyle(fontFamily = null); fun f() = style.copy(fontFamily = null) } }
enum class K8 { other, third; fun copy(fontFamily: Any?) = 1; fun f() = other.copy(fontFamily = null); companion object { fun g() = other.copy(fontFamily = null) }; class N { fun g() = other.copy(fontFamily = null) } }
class K9 { interface third; class other; fun f() = other.copy(fontFamily = null); fun g() = third.copy(fontFamily = null) }
class K10<style, T : RemoteTextStyle>(val t: T) { fun f() = style.copy(fontFamily = null); fun <fourth> g() = objpkg.fourth.copy(fontFamily = null) }
fun <other> v1() = other.copy(fontFamily = null)
fun v2() { class other; other.copy(fontFamily = null) }
fun v3() { val objpkg = 1; objlib.third.copy(fontFamily = null) }
class objlib2 { val third = RemoteTextStyle() }
fun v4(objlib: objlib2) = objlib.third.copy(fontFamily = null)
fun v5() { class Holder { val third = 1 }; val objlib = Holder(); objlib.third.hashCode() }
class objpkg2 : objlib.Shared { fun f() = objlib.Shared.style.copy(fontFamily = null) }
data class Style(val inner: RemoteTextStyle, val fontFamily: Any? = null) { fun g() = copy(fontFamily = null); fun h() = inner.copy(fontFamily = null); fun i() = inner.run { copy(fontFamily = null) }; fun j() = copy(inner = inner.copy(fontFamily = null), fontFamily = null) }
fun v6(s: Style) { s.copy(fontFamily = null); s.inner.copy(fontFamily = null); s.copy(fontFamily = null).inner.copy(fontFamily = null); with(s) { copy(fontFamily = null); inner.copy(fontFamily = null) }; val (a, b) = s; a.copy(fontFamily = null) }
fun RemoteTextStyle.v7(s: Style) { with(s) { copy(fontFamily = null) }; s.apply { copy(fontFamily = null); this@v7.copy(fontFamily = null) } }
