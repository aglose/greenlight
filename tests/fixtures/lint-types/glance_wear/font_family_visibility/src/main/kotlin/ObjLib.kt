package objlib
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
object style { fun copy(fontFamily: Any?) = 1 }
object other { fun copy(fontFamily: Any?) = 1 }
val third = RemoteTextStyle()
class fourth { companion object { fun copy(fontFamily: Any?) = 1 } }
enum class En { fifth; fun copy(fontFamily: Any?) = 1 }
typealias sixth = other
interface Shared { companion object { val style = RemoteTextStyle(); fun merge(fontFamily: Any?) = 1 } }
