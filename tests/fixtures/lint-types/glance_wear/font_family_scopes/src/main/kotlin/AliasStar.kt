package aliasstar
import androidx.compose.remote.creation.compose.state.rs
import androidx.wear.compose.remote.material3.*
import androidx.wear.compose.remote.material3.RemoteText as M3Text
import androidx.compose.remote.creation.compose.text.RemoteTextStyle as LibStyle
import androidx.compose.remote.creation.compose.text.*
import mine.*
fun f(s: RemoteTextStyle, l: LibStyle) {
    RemoteText("a".rs, fontFamily = null)
    M3Text("a".rs, fontFamily = null)
    RemoteTextStyle(fontFamily = null)
    RemoteTextStyle(fontFamily = null).copy(fontFamily = null)
    s.copy(fontFamily = null)
    l.copy(fontFamily = null)
    LibStyle(fontFamily = null)
}
