package outer
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import base.Other
import outer.names.*

class Screen(val style: RemoteTextStyle, val title: Other) {
    val body = RemoteTextStyle()
    val label = Other()
    fun make() = RemoteTextStyle()
    fun build() = Other()
    fun copy(fontFamily: RemoteFontFamily?) = this
    fun inside() { style.copy(fontFamily = null); title.copy(fontFamily = null); body.copy(fontFamily = null); label.copy(fontFamily = null); make().copy(fontFamily = null) }
    companion object {
        val fromInitializer = style.copy(fontFamily = null)
        fun f() { style.copy(fontFamily = null); title.copy(fontFamily = null); body.copy(fontFamily = null); label.copy(fontFamily = null) }
        fun g() { make().copy(fontFamily = null); build().copy(fontFamily = null); Part().style.copy(fontFamily = null); Kind.ONE.style.copy(fontFamily = null) }
        fun RemoteTextStyle.h() = copy(fontFamily = null)
        val shared = RemoteTextStyle()
    }
    class Part { val style = RemoteTextStyle(); fun f() { style.copy(fontFamily = null); title.copy(fontFamily = null); shared.copy(fontFamily = null) }
        class Deeper { fun f() { style.copy(fontFamily = null); title.copy(fontFamily = null); shared.copy(fontFamily = null) } } }
    class Nested : Base2() { fun f() { style.copy(fontFamily = null); title.copy(fontFamily = null); body.copy(fontFamily = null); label.copy(fontFamily = null) } }
    inner class Inner { fun f() { style.copy(fontFamily = null); title.copy(fontFamily = null); body.copy(fontFamily = null); label.copy(fontFamily = null) } }
    object Single { fun f() { style.copy(fontFamily = null); title.copy(fontFamily = null) } }
    interface Face { fun f() { style.copy(fontFamily = null); title.copy(fontFamily = null) } }
    enum class Kind(val style: RemoteTextStyle) { ONE(style.copy(fontFamily = null)), TWO(RemoteTextStyle()) { override fun f() { style.copy(fontFamily = null); title.copy(fontFamily = null) } }; open fun f() { style.copy(fontFamily = null); ONE.style.copy(fontFamily = null) }
        companion object { fun g() = style.copy(fontFamily = null); fun h() = ONE.style.copy(fontFamily = null); fun i() = entries.first().style.copy(fontFamily = null); fun j() = valueOf("ONE").style.copy(fontFamily = null) } }
    val anonymous = object { fun f() { style.copy(fontFamily = null); title.copy(fontFamily = null) } }
    fun local() { class L { fun f() { style.copy(fontFamily = null); title.copy(fontFamily = null) } }; object : Base2() { fun f() { style.copy(fontFamily = null); body.copy(fontFamily = null) } } }
    class Delegating(p: RemoteTextStyle) : Base3(style.copy(fontFamily = null), title.copy(fontFamily = null))
}
open class Base2
open class Base3(a: Any?, b: Any?)
