package base
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.ui.text.TextStyle
open class Other { fun copy(fontFamily: RemoteFontFamily?) = this }
open class Base {
    companion object {
        val Default = Other()
        val Mine = RemoteTextStyle()
        private val Secret = Other()
        private val Hidden = RemoteTextStyle()
        fun RemoteTextStyle(fontFamily: RemoteFontFamily?) = Other()
        fun make() = Other()
    }
}
open class Middle : Base()
open class Named { companion object Factory { val Default = Other() } }
open class PrivateCompanion { private companion object { val Default = Other(); val Mine = RemoteTextStyle() } }
interface WithCompanion { companion object { val Default = Other() } }
abstract class Gen<T> { companion object { val Default = Other() } }
val Secret = RemoteTextStyle()
val Hidden = Other()
fun make() = RemoteTextStyle()
