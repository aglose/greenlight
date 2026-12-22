package mine
import androidx.compose.remote.creation.compose.state.RemoteString
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
fun RemoteText(text: RemoteString, fontFamily: RemoteFontFamily?) {}
class RemoteTextStyle(val fontFamily: RemoteFontFamily? = null) { fun copy(fontFamily: RemoteFontFamily?) = this }
