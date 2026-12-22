package ext

import androidx.compose.remote.creation.compose.state.RemoteString
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.runtime.Composable

class Screen(val name: String)

@Composable
fun Screen.RemoteText(text: RemoteString, fontFamily: RemoteFontFamily?) {}

class Factory {
    operator fun invoke(fontFamily: RemoteFontFamily?) = 1
}

val Merge = Factory()
