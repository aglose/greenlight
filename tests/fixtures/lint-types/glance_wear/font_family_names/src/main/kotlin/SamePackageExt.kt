package r.samepackage

import androidx.compose.remote.creation.compose.state.RemoteString
import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.*
import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.runtime.Composable

class Screen

@Composable
fun Screen.RemoteText(text: RemoteString, fontFamily: RemoteFontFamily?) {}

val RemoteTextStyle: (RemoteFontFamily?) -> Int = { 1 }

@Composable
fun Screen.Content(family: RemoteFontFamily?) {
    RemoteText("ext".rs, fontFamily = family)
    RemoteText("library".rs, fontFamily = family, maxLines = 1)
}

@Composable
fun Top(screen: Screen, family: RemoteFontFamily?) {
    RemoteText("library".rs, fontFamily = family)
    with(screen) { RemoteText("ext".rs, fontFamily = family) }
}

fun value(family: RemoteFontFamily?) {
    RemoteTextStyle(family)
    RemoteTextStyle(fontFamily = family)
    RemoteTextStyle(null, null, null, null, family)
}
