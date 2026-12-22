package visuse
import androidx.compose.ui.text.*
import androidx.compose.remote.creation.compose.text.*
import vislib.*
fun u1(l: L) { l.shared.copy(fontFamily = null); l.priv.copy(fontFamily = null); l.mk().copy(fontFamily = null); l.pmk().copy(fontFamily = null) }
fun L.u2() { shared.copy(fontFamily = null); priv.copy(fontFamily = null); mk().copy(fontFamily = null); pmk().copy(fontFamily = null) }
class M : L() { fun u3() { shared.copy(fontFamily = null); priv.copy(fontFamily = null); mk().copy(fontFamily = null); pmk().copy(fontFamily = null) } }
fun u4() { style.copy(fontFamily = null); mkTop().copy(fontFamily = null) }
fun u5() { RemoteTextStyle(fontFamily = null); RemoteTextStyle(null, null, null, null, null) }
