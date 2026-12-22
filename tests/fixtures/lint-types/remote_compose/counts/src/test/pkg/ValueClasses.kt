package test.value

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext as C
import androidx.compose.ui.unit.Dp

// UAST has neither the initializers nor the primary constructor of a value class.

interface Shape

@JvmInline
value class V1(val a: Any = object : Shape { @Composable @RemoteComposable fun a() = C }) {
    init { object : Shape { @Composable @RemoteComposable fun b() = C } }
    constructor(b: Int) : this(object : Shape { @Composable @RemoteComposable fun c() = C }) {
        object : Shape { @Composable @RemoteComposable fun d() = C }
    }
    fun f(a: Any = object : Shape { @Composable @RemoteComposable fun e() = C }): Any = object : Shape { @Composable @RemoteComposable fun f() = C }
    val g: Any get() = object : Shape { @Composable @RemoteComposable fun g() = C }
}

@JvmInline
value class V2(val a: Any) {
    init { object : Shape { @Composable @RemoteComposable fun b() = C } }
}

@JvmInline
value class V3 private constructor(private val a: Any = object : Shape { @Composable @RemoteComposable fun a() = C }) : Shape {
    init { object : Shape { @Composable @RemoteComposable fun b() = C } }
    @Composable @RemoteComposable fun direct(d: Any = C) = C
}

inline class V4(val a: Any = object : Shape { @Composable @RemoteComposable fun a() = C })

class Hid {
    @Deprecated("x", level = DeprecationLevel.HIDDEN)
    val a: Any = object : Shape { @Composable @RemoteComposable fun a() = C }

    @Deprecated("x", level = DeprecationLevel.HIDDEN)
    val b: Any get() = object : Shape { @Composable @RemoteComposable fun a() = C }

    @Deprecated("x", ReplaceWith(""), DeprecationLevel.HIDDEN)
    constructor(a: Any = object : Shape { @Composable @RemoteComposable fun a() = C }) {
        object : Shape { @Composable @RemoteComposable fun b() = C }
    }

    init { object : Shape { @Composable @RemoteComposable fun c() = C } }

    companion object {
        @JvmStatic @Deprecated("x", ReplaceWith(""), DeprecationLevel.HIDDEN)
        @Composable @RemoteComposable fun a() = C
        @JvmStatic @Deprecated("x", level = DeprecationLevel.ERROR)
        @Composable @RemoteComposable fun b() = C
        @JvmStatic @Deprecated("x")
        @Composable @RemoteComposable fun c() = C
        @JvmStatic @Deprecated("HIDDEN")
        @Composable @RemoteComposable fun d() = C
        @JvmStatic @SinceKotlin("99.0")
        @Composable @RemoteComposable fun e() = C
        @JvmStatic
        val f: Any
            @Deprecated("x", level = DeprecationLevel.HIDDEN) @Composable @RemoteComposable get() = C
        @JvmStatic
        @Composable @RemoteComposable private inline fun g(x: () -> Unit) = C
        @JvmStatic @PublishedApi
        @Composable @RemoteComposable internal fun h() = C
        @JvmStatic
        @Composable @RemoteComposable fun i(vararg d: Dp) = C
        @JvmStatic
        @Composable @RemoteComposable fun j(a: Any?, vararg d: Any = arrayOf(C)) = C
    }
}

class HidCtor {
    @Deprecated("x", level = DeprecationLevel.HIDDEN)
    constructor(a: Any = 1) : super()
    constructor(b: Int) : super()
    init { object : Shape { @Composable @RemoteComposable fun c() = C } }
}
