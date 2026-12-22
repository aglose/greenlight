package b.wrapper

import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.runtime.Composable
import androidx.wear.compose.remote.material3.RemoteText

// An app's own wrapper beside the library's function, which its file imports.
@Composable
fun RemoteText(text: String, fontFamily: RemoteFontFamily? = null) {
    RemoteText(text.rs, fontFamily = fontFamily)
}

@Composable
fun RemoteText(text: Int, style: RemoteTextStyle = RemoteTextStyle(), fontFamily: RemoteFontFamily? = null) {
    RemoteText("$text", fontFamily)
    RemoteText("$text".rs, style = style)
    RemoteText(text = text.toString(), fontFamily = fontFamily)
}

@Composable
fun Screen(name: String, family: RemoteFontFamily, any: Any) {
    RemoteText("own", fontFamily = family)
    RemoteText(name, fontFamily = family)
    RemoteText(text = name, fontFamily = family)
    RemoteText(1, fontFamily = family)
    RemoteText(name.trim(), fontFamily = family)
    RemoteText(stringOf(), fontFamily = family)
    RemoteText(any as String, fontFamily = family)
    RemoteText(listOf("a").first(), fontFamily = family)
    listOf("a").forEach { RemoteText(it, fontFamily = family) }
    RemoteText(if (name == "") "a" else "b", fontFamily = family)
    RemoteText("library".rs, fontFamily = family)
    if (any is String) RemoteText(any, fontFamily = family)
    RemoteText(fontFamily = family, text = "own")
}

fun stringOf() = "a"
