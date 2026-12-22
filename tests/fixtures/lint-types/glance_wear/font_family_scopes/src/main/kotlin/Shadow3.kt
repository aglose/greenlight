package shadow3
import androidx.compose.remote.creation.compose.text.*
import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.remote.creation.compose.state.rs
import shadow3.inner.RemoteTextStyle
import shadow3.inner.RemoteText
fun f(s: RemoteTextStyle) { s.copy(fontFamily = null); RemoteTextStyle(fontFamily = null); RemoteText("a".rs, fontFamily = null); RemoteText("a", fontFamily = null) }
fun <RemoteTextStyle : base.Other> g(s: RemoteTextStyle) { s.copy(fontFamily = null) }
class H<RemoteTextStyle : base.Other>(val s: RemoteTextStyle) { fun f() = s.copy(fontFamily = null) }
