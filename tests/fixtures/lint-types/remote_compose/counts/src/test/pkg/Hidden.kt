package test.hidden

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext as C
import androidx.compose.ui.unit.Dp

// What `@Deprecated(level = HIDDEN)` and `@SinceKotlin` of a version to come leave to UAST.

interface Shape
open class Base(vararg a: Any?)

class Getters {
    val a: Any
        @Deprecated("x", level = DeprecationLevel.HIDDEN) @Composable @RemoteComposable get() = C
    @get:Deprecated("x", level = DeprecationLevel.HIDDEN)
    val b: Any
        @Composable @RemoteComposable get() = C
    @get:JvmSynthetic
    val c: Any
        @Composable @RemoteComposable get() = C
    val d: Any
        @SinceKotlin("99.0") @Composable @RemoteComposable get() = C
    @SinceKotlin("99.0")
    val e: Any
        @Composable @RemoteComposable get() = C
    @SinceKotlin("99.0")
    @Composable @RemoteComposable fun f() = C
    @SinceKotlin("1.0")
    @Composable @RemoteComposable fun g() = C
    companion object {
        @JvmStatic
        @get:Deprecated("x", level = DeprecationLevel.HIDDEN)
        val b: Any
            @Composable @RemoteComposable get() = C
    }
}

@get:Deprecated("x", level = DeprecationLevel.HIDDEN)
val topB: Any
    @Composable @RemoteComposable get() = C

class P1 @Deprecated("x", level = DeprecationLevel.HIDDEN) constructor(a: Any) : Base(object : Shape { @Composable @RemoteComposable fun a() = C }) {
    init { object : Shape { @Composable @RemoteComposable fun b() = C } }
}
class P2 @Deprecated("x", level = DeprecationLevel.HIDDEN) constructor(a: Any = object : Shape { @Composable @RemoteComposable fun a() = C }, val b: Any = object : Shape { @Composable @RemoteComposable fun b() = C })
class P3 @Deprecated("x", level = DeprecationLevel.HIDDEN) constructor(a: Any) {
    init { object : Shape { @Composable @RemoteComposable fun b() = C } }
    constructor() : this(1)
}
class P4 {
    @Deprecated("x", level = DeprecationLevel.HIDDEN)
    constructor() : super()
    init { object : Shape { @Composable @RemoteComposable fun b() = C } }
}
class P5 @SinceKotlin("99.0") constructor(a: Any = 1) {
    init { object : Shape { @Composable @RemoteComposable fun b() = C } }
}
class P7(a: Dp) : Base(object : Shape { @Composable @RemoteComposable fun a() = C }) {
    init { object : Shape { @Composable @RemoteComposable fun b() = C } }
}
class P8(a: Dp, val b: Any = object : Shape { @Composable @RemoteComposable fun a() = C }) {
    init { object : Shape { @Composable @RemoteComposable fun b() = C } }
}
class P9 private constructor(a: Dp, val b: Any = object : Shape { @Composable @RemoteComposable fun a() = C }) {
    init { object : Shape { @Composable @RemoteComposable fun b() = C } }
}
class P10 {
    constructor(a: Dp, b: Any = object : Shape { @Composable @RemoteComposable fun a() = C }) { object : Shape { @Composable @RemoteComposable fun c() = C } }
    init { object : Shape { @Composable @RemoteComposable fun b() = C } }
}
annotation class A1(val x: Int) {
    companion object { val x = object : Shape { @Composable @RemoteComposable fun b() = C }
        init { object : Shape { @Composable @RemoteComposable fun c() = C } }
    }
}
object O1 {
    init { object : Shape { @Composable @RemoteComposable fun c() = C } }
    val a = object : Shape { @Composable @RemoteComposable fun b() = C }
    const val b = 1
}
fun interface F { @Composable @RemoteComposable fun f(a: Any = C) }
val fi = F { C }
interface Fun2 { @Composable @RemoteComposable fun f(a: Any = object : Shape { @Composable @RemoteComposable fun c() = C }): Any = C }
class Priv3 { private class In { @Composable @RemoteComposable fun f() = C } ; protected class In2 { @Composable @RemoteComposable private fun f() = C } }
class NoArgs() { init { object : Shape { @Composable @RemoteComposable fun c() = C } } }
open class Prop(open val a: Any = object : Shape { @Composable @RemoteComposable fun c() = C })
class Prop2(override val a: Any = object : Shape { @Composable @RemoteComposable fun c() = C }) : Prop()
class Prop3(@JvmField val a: Any = object : Shape { @Composable @RemoteComposable fun c() = C })
class Prop4(@JvmSynthetic val a: Any = object : Shape { @Composable @RemoteComposable fun c() = C })
class Prop5(@Deprecated("x", level = DeprecationLevel.HIDDEN) val a: Any = object : Shape { @Composable @RemoteComposable fun c() = C })
@SuppressWarnings("x") data class Prop6(val a: Any = object : Shape { @Composable @RemoteComposable fun c() = C }, val b: Dp = TODO()) { val c = object : Shape { @Composable @RemoteComposable fun c() = C } }
