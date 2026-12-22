package b.data

import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle

data class Theme(val style: RemoteTextStyle, val fontFamily: RemoteFontFamily?) {
    fun own() = copy(fontFamily = null)
    fun RemoteTextStyle.inside() = copy(fontFamily = null)
    fun inStyle() = style.run { copy(fontFamily = null) }
    fun both() = style.run { this@Theme.copy(fontFamily = null) }
}

fun RemoteTextStyle.toTheme(theme: Theme) = theme.apply { copy(fontFamily = null) }

fun RemoteTextStyle.toTheme2(theme: Theme) = theme.apply { copy(style = this@toTheme2, fontFamily = null) }

fun RemoteTextStyle.toTheme3(theme: Theme) = theme.run { copy(null, null, null, null, null) }

fun RemoteTextStyle.toTheme4(theme: Theme) = with(theme) { copy(this@toTheme4, null) }

fun RemoteTextStyle.toTheme5(theme: Theme) = with(theme) { copy(color = null, fontFamily = null) }

fun RemoteTextStyle.local() {
    data class Local(val fontFamily: RemoteFontFamily?) {
        fun change() = copy(fontFamily = null)
    }
    Local(null).run { copy(fontFamily = null) }
    Local(null).copy(fontFamily = null)
}

fun RemoteTextStyle.extends(theme: Theme) {
    fun Theme.change() = copy(fontFamily = null)
    theme.change()
    val f: Theme.() -> Theme = { copy(fontFamily = null) }
}

private data class Hidden private constructor(val fontFamily: RemoteFontFamily?) {
    companion object {
        fun RemoteTextStyle.make(hidden: Hidden) = hidden.run { copy(fontFamily = null) }
    }
}
