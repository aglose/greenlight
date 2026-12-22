package inherit
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default
import base.*

class Direct : Base() {
    val a = Default.copy(fontFamily = null)
    fun f() = Default.copy(fontFamily = null)
    fun mine() = Mine.copy(fontFamily = null)
    fun call() = RemoteTextStyle(fontFamily = null)
    fun made() = make().copy(fontFamily = null)
    fun secret() = Secret.copy(fontFamily = null)
    fun hidden() = Hidden.copy(fontFamily = null)
    class Nested { fun f() = Default.copy(fontFamily = null) }
    inner class Inner { fun f() = Default.copy(fontFamily = null) }
    companion object { fun f() = Default.copy(fontFamily = null) }
    object O { val x = Default.copy(fontFamily = null) }
}
class Indirect : Middle() { fun f() = Default.copy(fontFamily = null) }
class OfNamed : Named() { fun f() = Default.copy(fontFamily = null) }
class OfPrivate : PrivateCompanion() { fun f() = Default.copy(fontFamily = null) }
class OfInterface : WithCompanion { fun f() = Default.copy(fontFamily = null) }
class OfGeneric : Gen<Int>() { fun f() = Default.copy(fontFamily = null) }
object Obj : Base() { fun f() = Default.copy(fontFamily = null) }
val anonymous = object : Base() { fun f() = Default.copy(fontFamily = null) }
fun local() {
    class Local : Base() { fun f() = Default.copy(fontFamily = null) }
    Default.copy(fontFamily = null)
    val Default = RemoteTextStyle.Default
    class Local2 : Base() { fun f() = Default.copy(fontFamily = null) }
    object : Middle() { fun f() = Default.copy(fontFamily = null) }
}
class Args(val s: Any?) : Base()
class SuperArgs : Super(Default.copy(fontFamily = null))
open class Super(a: Any?) { companion object { val Default = Other() } }
class OwnCompanion : Base() { companion object { val Default = RemoteTextStyle() }; fun f() = Default.copy(fontFamily = null) }
class OwnMember : Base() { val Default = RemoteTextStyle.Default; fun f() = Default.copy(fontFamily = null) }
class OuterMember { val Default = RemoteTextStyle(); inner class I : Base() { fun f() = Default.copy(fontFamily = null) } }
fun ext(b: Base) = b.run { Default.copy(fontFamily = null) }
fun Base.ext() = Default.copy(fontFamily = null)
enum class En { A { override fun f() = Default.copy(fontFamily = null) }; open fun f(): Any = Default.copy(fontFamily = null); companion object { val Default = Other() } }
