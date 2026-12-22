package vislib
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.ui.text.TextStyle
open class L {
    protected val shared = RemoteTextStyle()
    private val priv = RemoteTextStyle()
    protected fun mk() = RemoteTextStyle()
    private fun pmk() = RemoteTextStyle()
    protected class RTS(val a: Any?)
}
val L.shared: TextStyle get() = TextStyle()
val L.priv: TextStyle get() = TextStyle()
fun L.mk() = TextStyle()
fun L.pmk() = TextStyle()
val style = TextStyle()
fun mkTop() = TextStyle()
