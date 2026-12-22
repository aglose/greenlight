package aliasstar2
import androidx.compose.remote.creation.compose.state.rs
import mine.*
import mine.RemoteText as MyText
import mine.RemoteTextStyle as MyStyle
import androidx.wear.compose.remote.material3.*
import androidx.compose.remote.creation.compose.text.*
fun f(s: RemoteTextStyle, l: MyStyle) {
    RemoteText("a".rs, fontFamily = null)
    MyText("a".rs, fontFamily = null)
    RemoteTextStyle(fontFamily = null)
    s.copy(fontFamily = null)
    l.copy(fontFamily = null)
}
