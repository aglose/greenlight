package test.statics

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext as C
import androidx.compose.ui.unit.Dp

// A `@JvmStatic` function of a companion is two methods to UAST, if Java can call it.

typealias Size = Dp

@JvmInline
value class Wrap(val v: Any)

@JvmInline
value class WrapG<T>(val v: T)

fun use(vararg any: Any?) {}

abstract class Sup {
    abstract fun over()
    abstract val prop: Any
}

class Statics {
    companion object : Sup() {
        @JvmStatic @Composable @RemoteComposable
        fun <T : Dp> boundedByValue(a: T) = use(C)

        @JvmStatic @Composable @RemoteComposable
        fun <T> boundedWhere(a: T) where T : Wrap { use(C) }

        @JvmStatic @Composable @RemoteComposable
        fun <T> boundedNothing(a: T): Unit = use(C)

        @JvmStatic @Composable @RemoteComposable
        fun aliased(a: Size) { use(C) }

        @JvmStatic @Composable @RemoteComposable
        fun genericValue(a: WrapG<Int>) { use(C) }

        @JvmStatic @Composable @RemoteComposable
        fun arrayOfValue(a: Array<Dp>) { use(C) }

        @JvmStatic @Composable @RemoteComposable
        suspend fun suspending() { use(C) }

        @JvmStatic @Composable @RemoteComposable
        suspend fun suspendingValue(): Dp { use(C); TODO() }

        @JvmStatic @Composable @RemoteComposable
        protected fun protectedStatic() { use(C) }

        @JvmStatic @Composable @RemoteComposable
        override fun over() { use(C) }

        @JvmStatic
        override val prop: Any
            @Composable @RemoteComposable get() = C

        @JvmStatic @Composable @RemoteComposable
        external fun ext(a: RemoteModifier)

        @JvmStatic @Composable @RemoteComposable
        @Deprecated("x", level = DeprecationLevel.HIDDEN)
        fun hidden() { use(C) }

        @JvmStatic
        @Deprecated("x", level = DeprecationLevel.HIDDEN)
        val hiddenProp: Any
            @Composable @RemoteComposable get() = C

        @JvmStatic @JvmOverloads @Composable @RemoteComposable
        fun overloadsValue(a: Int = 1, d: Dp? = null) { use(C) }

        @JvmStatic
        internal val internalProp: Any
            @Composable @RemoteComposable get() = C

        @JvmStatic
        private val privateProp: Any
            @Composable @RemoteComposable get() = C

        @JvmStatic
        protected val protectedProp: Any
            @Composable @RemoteComposable get() = C

        @JvmStatic
        internal val internalValue: Dp
            @Composable @RemoteComposable get() { use(C); TODO() }

        @JvmStatic
        var both: Any
            @Composable @RemoteComposable get() = C
            set(value) { use(C) }

        @JvmStatic
        inline val inlined: Any
            @Composable @RemoteComposable get() = C

        @JvmStatic @Composable @RemoteComposable
        operator fun invoke() { use(C) }

        @JvmStatic @Composable @RemoteComposable
        fun nullableAlias(a: Size?) { use(C) }

        @JvmStatic @Composable @RemoteComposable
        fun function(a: (Dp) -> Dp, b: suspend () -> Unit, c: Dp.() -> Unit) { use(C) }

        @JvmStatic @Composable @RemoteComposable
        fun nothing(a: Nothing?): Nothing { use(C); TODO() }

        @JvmStatic @Composable @RemoteComposable
        fun resultValue(): Result<Int> { use(C); TODO() }

        @JvmStatic @Composable @RemoteComposable
        fun resultAndValue(a: Result<Int>?, b: Array<Result<Int>>) { use(C); TODO() }

        @JvmStatic @Composable @RemoteComposable
        fun uarray(a: UIntArray) { use(C) }

        @JvmStatic @Composable @RemoteComposable
        fun duration(a: kotlin.time.Duration) { use(C) }

        @JvmStatic @Composable @RemoteComposable
        fun color(a: androidx.compose.ui.graphics.Color, m: RemoteModifier) { use(C) }

        @JvmStatic @Composable @RemoteComposable
        fun unknownType(a: DoesNotExist) { use(C) }

        @JvmStatic @Composable @RemoteComposable
        fun `with space`() { use(C) }

        @JvmStatic @JvmSynthetic @JvmName("zz") @Composable @RemoteComposable
        fun synth() { use(C) }

        @kotlin.jvm.JvmStatic @Composable @RemoteComposable
        fun qualified() { use(C) }

        @[JvmStatic Composable RemoteComposable]
        fun listed() { use(C) }
    }
}

enum class E {
    A;
    companion object {
        @JvmStatic @Composable @RemoteComposable
        fun f() { use(C) }
    }
}

@JvmInline
value class V(val x: Int) {
    companion object {
        @JvmStatic @Composable @RemoteComposable
        fun f() { use(C) }
        @JvmStatic val g: Any @Composable @RemoteComposable get() = C
    }
}

annotation class Ann {
    companion object {
        @JvmStatic @Composable @RemoteComposable
        fun f() { use(C) }
        @JvmStatic val g: Any @Composable @RemoteComposable get() = C
    }
}

private class Priv {
    companion object {
        @JvmStatic @Composable @RemoteComposable
        fun f() { use(C) }
    }
}

private class Priv2 {
    private companion object Named {
        @JvmStatic @Composable @RemoteComposable
        fun f() { use(C) }
    }
}

interface I {
    companion object {
        @JvmStatic @Composable @RemoteComposable
        fun f() { use(C) }
        @JvmStatic @Composable @RemoteComposable
        fun g(a: Dp) { use(C) }
    }
}

sealed interface SI {
    companion object {
        @JvmStatic @Composable @RemoteComposable
        fun f() { use(C) }
    }
}

data class DC(val x: Any = C) {
    companion object {
        @JvmStatic @Composable @RemoteComposable
        fun f() { use(C) }
    }
}

object O {
    object N {
        @JvmStatic @Composable @RemoteComposable
        fun f() { use(C) }
    }
    class M {
        companion object {
            @JvmStatic @Composable @RemoteComposable
            fun f() { use(C) }
        }
    }
}
