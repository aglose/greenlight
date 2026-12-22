package visuse
import androidx.compose.remote.creation.compose.text.RemoteTextStyle as RR
private val style = RR()
private fun mkTop() = RR()
private class RemoteTextStyle(a: Any?, b: Any?, c: Any?, d: Any?, fontFamily: Any?) { constructor(fontFamily: Any?) : this(1, 2, 3, 4, 5) }
fun w() { style.copy(fontFamily = null); mkTop().copy(fontFamily = null) }
