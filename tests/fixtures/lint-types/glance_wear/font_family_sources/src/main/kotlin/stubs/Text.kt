package androidx.compose.remote.creation.compose.text

abstract class RemoteFontFamily {
    companion object {
        val Default = object : RemoteFontFamily() {}
        val SansSerif = object : RemoteFontFamily() {}
    }
}

class RemoteTextStyle(
    val color: Int = 0,
    val fontFamily: RemoteFontFamily? = null,
) {
    constructor(name: String, fontFamily: RemoteFontFamily?) : this(name.length)

    fun copy(color: Int = this.color, fontFamily: RemoteFontFamily? = this.fontFamily): RemoteTextStyle =
        RemoteTextStyle(color = color, fontFamily = fontFamily)

    fun merge(other: RemoteTextStyle? = null, fontFamily: RemoteFontFamily? = null): RemoteTextStyle =
        copy(fontFamily = fontFamily ?: other?.fontFamily)

    companion object {
        val Default = RemoteTextStyle()

        fun copy(fontFamily: RemoteFontFamily?) = Default
    }

    object Nested {
        fun copy(fontFamily: RemoteFontFamily?) = Default
    }
}
