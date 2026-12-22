package shadow3.inner
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
class RemoteTextStyle(val fontFamily: RemoteFontFamily? = null) { fun copy(fontFamily: RemoteFontFamily?) = this }
fun RemoteText(s: String, fontFamily: RemoteFontFamily?) {}
