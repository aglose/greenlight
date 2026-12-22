@file:JvmMultifileClass
@file:JvmName("Multifile")

package app.multifile

import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default

val property = Default.copy(fontFamily = null)

private val private = Default.copy(fontFamily = null)

@JvmField
val field = Default.copy(fontFamily = null)

var accessors: RemoteTextStyle = Default.copy(fontFamily = null)
    get() = field.copy(fontFamily = null)

val delegated by lazy { Default.copy(fontFamily = null) }

val getter get() = Default.copy(fontFamily = null)

val lambda = { Default.copy(fontFamily = null) }

val anonymous = object : Runnable {
    val style = Default.copy(fontFamily = null)

    override fun run() {
        Default.copy(fontFamily = null)
    }
}

fun function(style: RemoteTextStyle = Default.copy(fontFamily = null)) = Default.copy(fontFamily = null)

class Member {
    val property = Default.copy(fontFamily = null)
}
