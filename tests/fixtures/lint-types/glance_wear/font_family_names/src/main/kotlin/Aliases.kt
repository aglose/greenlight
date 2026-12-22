package b.aliases

import androidx.compose.remote.creation.compose.text.RemoteTextStyle as Style
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import b.aliases.other.RemoteText as Text
import b.aliases.other.Text as RemoteText
import b.aliases.other.RemoteTextStyle

typealias Mine = RemoteTextStyle
typealias Library = Style

fun use(family: RemoteFontFamily?) {
    Text("a", fontFamily = family)
    RemoteText("a", fontFamily = family)
    RemoteTextStyle(fontFamily = family)
    Mine(fontFamily = family)
    Library(fontFamily = family)
    Library(fontFamily = family).copy(fontFamily = family)
    Mine(fontFamily = family).copy(fontFamily = family)
}
