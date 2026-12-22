package puse
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.ui.text.TextStyle
import plib.Own
import plib.it2
import plib.mk
import plib.pick
import plib.copy
class K {
    fun f() { it2.copy(fontFamily = null); mk().copy(fontFamily = null); pick(it2).copy(fontFamily = null) }
    class N { fun f() { it2.copy(fontFamily = null); mk().copy(fontFamily = null); pick(it2).copy(fontFamily = null); K.it2.copy(fontFamily = null) } }
    companion object : Own() { fun g() { it2.copy(fontFamily = null); mk().copy(fontFamily = null) } }
}
class K1 { fun f() { it2.copy(fontFamily = null); mk().copy(fontFamily = null) }; val o = object : Own() { val z = it2.copy(fontFamily = null); fun g() = mk().copy(fontFamily = null) } ; fun g() = object : Own() { inner class I { fun f() = it2.copy(fontFamily = null) } } }
object O : Own() { fun f() = it2.copy(fontFamily = null); class N { fun f() = it2.copy(fontFamily = null) } }
class K2 : Own() { companion object { fun g(k: K2) = k.it2.copy(fontFamily = null); fun h() = it2.copy(fontFamily = null) } ; class N { fun f(k: K2, o: Own) { k.it2.copy(fontFamily = null) ; k.run { it2.copy(fontFamily = null) } } } }
fun RemoteTextStyle.x(o: Own) = o.run { merge(fontFamily = null) }
