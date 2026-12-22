package app.aliases

import androidx.compose.remote.creation.compose.layout.RemoteText as Text
import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle as Style
import androidx.compose.runtime.Composable

typealias RemoteStyle = androidx.compose.remote.creation.compose.text.RemoteTextStyle

@Composable
fun Aliases() {
    Text("alias".rs, fontFamily = RemoteFontFamily.Cursive)
    Style(fontFamily = RemoteFontFamily.Cursive)
    RemoteStyle(fontFamily = RemoteFontFamily.Cursive)
    Style(fontFamily = null).copy(fontFamily = RemoteFontFamily.Cursive)
}
