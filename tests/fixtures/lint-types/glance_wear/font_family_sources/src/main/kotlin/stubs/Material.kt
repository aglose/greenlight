package androidx.wear.compose.remote.material3

import androidx.compose.remote.creation.compose.text.RemoteFontFamily

fun RemoteText(text: String, fontFamily: RemoteFontFamily? = null) {}

fun OtherText(text: String, fontFamily: RemoteFontFamily? = null) {
    RemoteText(text, fontFamily)
}
