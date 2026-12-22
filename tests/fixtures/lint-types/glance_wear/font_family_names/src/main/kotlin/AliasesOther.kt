package b.aliases.other

import androidx.compose.remote.creation.compose.text.RemoteFontFamily

fun RemoteText(text: String, fontFamily: RemoteFontFamily?) {}

fun Text(text: String, fontFamily: RemoteFontFamily?) {}

data class RemoteTextStyle(val fontFamily: RemoteFontFamily?)
