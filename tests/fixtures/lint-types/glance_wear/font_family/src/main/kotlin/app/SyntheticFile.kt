@file:JvmSynthetic

package app.syntheticfile

import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default

val property = Default.copy(fontFamily = null)

val getter get() = Default.copy(fontFamily = null)

fun function() = Default.copy(fontFamily = null)

class Member {
    val property = Default.copy(fontFamily = null)
}
