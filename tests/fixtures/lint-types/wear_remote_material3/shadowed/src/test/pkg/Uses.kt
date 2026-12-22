package test.w

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp
import androidx.wear.compose.material3.LocalContentColor
import androidx.wear.compose.material.LocalTextStyle
import androidx.wear.compose.material.LocalContentColor as IMPORT_ALIAS_0
import androidx.wear.compose.material.LocalContentColor as Other

// What hides the objects, and where UAST has no reference to them.

interface Shape
fun use(vararg any: Any?): Any = any
operator fun Any.invoke(vararg a: Any?): Any = a

open class Comp { companion object { val LocalContentColor = 1 } ; object LocalTextStyle }

class FromComp : Comp() {
    @RemoteComposable
    fun a() { use(LocalContentColor); use(LocalTextStyle); use(IMPORT_ALIAS_0) }
}

context(LocalContentColor: Int)
@RemoteComposable
fun ctx() { use(LocalContentColor); use(LocalTextStyle) }

@RemoteComposable
fun guard(p: Any) {
    when (p) { is Int if LocalContentColor == p -> LocalTextStyle; else -> LocalContentColor }
    use(LocalContentColor)(LocalTextStyle)
    (LocalContentColor)(1)
    IMPORT_ALIAS_0(1)
    LocalContentColor(1)
    Other(LocalContentColor)
    val (a = LocalContentColor) = p
    IMPORT_ALIAS_0.Nested
    LocalContentColor.current.let { LocalTextStyle.current }
    val LocalContentColor = 1
    use(LocalContentColor)
}

class Members(val a: Any = LocalContentColor) {
    val b: Any = LocalContentColor
    @get:RemoteComposable val c: Any = LocalContentColor
    @get:RemoteComposable val d by lazy { LocalContentColor }
    @RemoteComposable fun e(a: Any = LocalContentColor) = LocalContentColor
    val f @RemoteComposable get() = LocalContentColor
    context(d: Dp) val g: Any @RemoteComposable get() = LocalContentColor
    @Deprecated("x", level = DeprecationLevel.HIDDEN) @RemoteComposable fun h() = LocalContentColor
    val i: Any @Deprecated("x", level = DeprecationLevel.HIDDEN) @RemoteComposable get() = LocalContentColor
    companion object {
        @JvmStatic @RemoteComposable fun e(a: Any = LocalContentColor) = LocalContentColor
        @JvmStatic @Deprecated("x", level = DeprecationLevel.HIDDEN) @RemoteComposable fun h() = LocalContentColor
        val z = LocalContentColor
    }
    init { use(LocalContentColor) }
}
annotation class An { companion object { @JvmStatic @RemoteComposable fun e(a: Any = LocalContentColor) = LocalContentColor } }

@RemoteComposable
fun nest() {
    class V @Deprecated("x", level = DeprecationLevel.HIDDEN) constructor(val a: Any = LocalContentColor, b: Any = LocalContentColor)
    class U(val a: Any = LocalContentColor, b: Any = LocalContentColor) { val c = LocalContentColor; init { use(LocalContentColor) } }
    data class T(val a: Any = LocalContentColor)
    object : Shape {
        val a = LocalContentColor
        val b by lazy { LocalContentColor }
        fun c() = LocalContentColor
        @RemoteComposable fun d() = LocalContentColor
        val e get() = LocalContentColor
        init { use(LocalContentColor) }
        fun f() { object : Shape { @RemoteComposable fun g() { fun h() = LocalContentColor }; val i = LocalContentColor } }
    }
    val x = { a: Any -> LocalContentColor }
    val y = fun(): Any = LocalContentColor
    "${LocalContentColor} $LocalTextStyle"
    LocalContentColor.current + LocalContentColor.current
    LocalContentColor
        .current
    androidx.wear.compose.material3.LocalContentColor
    androidx.wear.compose.material3.LocalContentColor.current
}
/* é😀 */ @RemoteComposable fun é(é: Any = LocalContentColor) = "😀" + LocalContentColor
@get:RemoteComposable
val top: Any get() = LocalContentColor
@RemoteComposable
@Suppress("LocalContentColorUsage")
fun sup() { use(LocalContentColor); use(LocalTextStyle) }
