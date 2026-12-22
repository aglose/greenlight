package a.star

import androidx.compose.remote.creation.compose.state.RemoteString
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.runtime.Composable

@Composable
fun RemoteText(text: RemoteString, fontFamily: RemoteFontFamily?) {}

class RemoteTextStyle(val fontFamily: RemoteFontFamily?) {
    fun copy(fontFamily: RemoteFontFamily?) = this
}
