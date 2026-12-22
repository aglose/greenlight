package v.ext

import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle

class Fact { operator fun invoke(fontFamily: String) = 1 }

class Members {
    val RemoteTextStyle.copy: Fact get() = Fact()
    fun a(style: RemoteTextStyle) = style.copy(fontFamily = "a")
    fun b(style: RemoteTextStyle) = style.run { copy(fontFamily = "a") }
    fun c(style: RemoteTextStyle) = style.copy(fontFamily = null)
    fun d(style: RemoteTextStyle, family: RemoteFontFamily) = style.copy(fontFamily = family)
}

operator fun RemoteTextStyle.Companion.invoke(fontFamily: String) = 1

fun qualified(family: RemoteFontFamily, nullable: RemoteFontFamily?) {
    androidx.compose.remote.creation.compose.text.RemoteTextStyle(fontFamily = "a")
    androidx.compose.remote.creation.compose.text.RemoteTextStyle(fontFamily = family)
    RemoteTextStyle(fontFamily = family)
    RemoteTextStyle(fontFamily = nullable)
    RemoteTextStyle(fontFamily = null)
    RemoteTextStyle(fontFamily = RemoteFontFamily.Serif)
}
