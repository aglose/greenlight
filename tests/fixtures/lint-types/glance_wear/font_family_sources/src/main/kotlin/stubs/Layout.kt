package androidx.compose.remote.creation.compose.layout

import androidx.compose.remote.creation.compose.text.RemoteFontFamily

fun RemoteText(text: String, fontFamily: RemoteFontFamily? = null) {}

fun RemoteText(text: String, size: Int, fontFamily: String?) {}

fun String.RemoteText(fontFamily: RemoteFontFamily?) {}

fun RemoteText(size: Int, fontFamily: () -> RemoteFontFamily) {}

object Scope {
    fun RemoteText(text: String, fontFamily: RemoteFontFamily?) {}
}
