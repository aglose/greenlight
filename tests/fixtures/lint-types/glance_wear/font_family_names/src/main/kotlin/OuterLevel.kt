package b.outer

import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle

class Mine(val name: String) {
    fun copy(fontFamily: String) = this
    fun merge(fontFamily: Int) = this
}

fun copy(fontFamily: Long) = 1

class RemoteFont(val name: String)

// The style's own copy is the nearest by its names, and does not take the argument.
fun types(style: RemoteTextStyle, mine: Mine, font: RemoteFont) {
    with(mine) {
        with(style) {
            copy(fontFamily = "serif")
            copy(fontFamily = null)
            merge(fontFamily = 1)
            merge(fontFamily = name.length)
            copy(fontFamily = name)
        }
    }
    style.run { copy(fontFamily = 1L) }
    style.apply { copy(fontFamily = System.currentTimeMillis()) }
}

fun RemoteTextStyle.copy(fontFamily: RemoteFont) = this

fun RemoteTextStyle.merge(fontFamily: RemoteFont?, extra: Int = 0) = this

fun ext(style: RemoteTextStyle, font: RemoteFont) {
    style.copy(fontFamily = font)
    style.run { copy(fontFamily = font) }
    style.run { copy(fontFamily = RemoteFont("a")) }
    style.merge(fontFamily = font)
    style.merge(fontFamily = null)
    style.merge(fontFamily = null, extra = 1)
    style.copy(fontFamily = listOf(font).first())
    style.copy(fontFamily = font.let { it })
    listOf(font).map { style.copy(fontFamily = it) }
}

// A function of the constructor's name, for other arguments.
fun RemoteTextStyle(fontFamily: String) = RemoteTextStyle()

fun RemoteTextStyle(fontFamily: RemoteFont, color: Int) = RemoteTextStyle()

fun constructors(font: RemoteFont) {
    RemoteTextStyle(fontFamily = "serif")
    RemoteTextStyle(fontFamily = font.name)
    RemoteTextStyle("serif")
    RemoteTextStyle(fontFamily = font, color = 1)
    RemoteTextStyle(fontFamily = null)
}
