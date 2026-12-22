package app.own

import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle

fun RemoteText(text: String, fontFamily: RemoteFontFamily? = null) {}

class RemoteTextStyleHolder(val fontFamily: RemoteFontFamily?)

fun RemoteTextStyle.merge(fontFamily: RemoteFontFamily?, times: Int) = this

fun use(style: RemoteTextStyle) {
    RemoteText(text = "another function", fontFamily = RemoteFontFamily.SansSerif)
    RemoteTextStyleHolder(fontFamily = RemoteFontFamily.SansSerif)
    style.merge(fontFamily = RemoteFontFamily.SansSerif, times = 2)
}
