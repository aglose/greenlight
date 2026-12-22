package loc

import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.ui.text.TextStyle

val r = RemoteTextStyle()
val t = TextStyle()
fun RemoteTextStyle.toT() = TextStyle()
fun TextStyle.toR() = RemoteTextStyle()

// The condition sees what the body declares.
fun condition() {
    do {
        val r = TextStyle()
        val t = RemoteTextStyle()
    } while (r.copy(fontFamily = null) == null || t.copy(fontFamily = null) == null)
    r.copy(fontFamily = null)
    t.copy(fontFamily = null)
}

fun itself() {
    for (r in listOf(r.copy(fontFamily = null).toT())) r.copy(fontFamily = null)
    for (t in listOf(t.copy(fontFamily = null).toR())) t.copy(fontFamily = null)
    when (val r = r.copy(fontFamily = null).toT()) { else -> r.copy(fontFamily = null) }
    when (val t = t.copy(fontFamily = null).toR()) { else -> t.copy(fontFamily = null) }
    val r = r.copy(fontFamily = null).toT()
    r.copy(fontFamily = null)
    val t = t.copy(fontFamily = null).toR()
    t.copy(fontFamily = null)
}
