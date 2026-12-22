package app.layout

import androidx.compose.remote.creation.compose.layout.*
import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.runtime.Composable

@RemoteComposable
@Composable
fun Layout() {
    RemoteText("star import".rs, fontFamily = RemoteFontFamily.Cursive)
    RemoteColumn { RemoteText("in content".rs, fontFamily = RemoteFontFamily.Cursive) }
    RemoteText("no family".rs)
}
