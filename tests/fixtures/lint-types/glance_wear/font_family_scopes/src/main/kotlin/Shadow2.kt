package shadow2
import androidx.compose.remote.creation.compose.text.*
import base.Other
// a class of the same package beats the star import
class RemoteTextStyle(val fontFamily: RemoteFontFamily? = null) { fun copy(fontFamily: RemoteFontFamily?) = this
    companion object { val Default = RemoteTextStyle() } }
fun f(s: RemoteTextStyle, t: androidx.compose.remote.creation.compose.text.RemoteTextStyle) {
    s.copy(fontFamily = null); RemoteTextStyle(fontFamily = null); RemoteTextStyle.Default.copy(fontFamily = null)
    t.copy(fontFamily = null); androidx.compose.remote.creation.compose.text.RemoteTextStyle.Default.copy(fontFamily = null)
    listOf(s).map { it.copy(fontFamily = null) }; listOf(t).map { it.copy(fontFamily = null) }
}
