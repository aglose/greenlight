package r.receivers

import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.runtime.Composable
import androidx.wear.compose.remote.material3.RemoteText
import ext.RemoteText
import ext.Screen

@Composable
fun Screen.Content(family: RemoteFontFamily?) {
    RemoteText("ext".rs, fontFamily = family)
    this.RemoteText("ext".rs, fontFamily = family)
    RemoteText(text = "ext".rs, fontFamily = family)
    RemoteText(name.rs, null, fontFamily = family)
    RemoteText(name.rs, fontFamily = family, maxLines = 2)
}

@Composable
fun Top(screen: Screen, family: RemoteFontFamily?) {
    RemoteText("library".rs, fontFamily = family)
    with(screen) { RemoteText("ext".rs, fontFamily = family) }
    screen.RemoteText("ext".rs, fontFamily = family)
}
