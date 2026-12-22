package test.context

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp

// A context parameter hides a top-level name. One of a value class leaves an accessor without a method
// and a `@JvmStatic` function with one.

fun use(vararg any: Any?) {}

context(d: Int)
val topInt: Any
    @Composable @RemoteComposable get() = LocalDensity

context(d: Dp)
val topDp: Any
    @Composable @RemoteComposable get() = LocalDensity

context(d: Dp)
val topDpDp: Dp
    @Composable @RemoteComposable get() { use(LocalDensity); TODO() }

context(d: Int)
val Int.topExt: Any
    @Composable @RemoteComposable get() = LocalDensity

context(d: Int)
@Composable
@RemoteComposable
fun topFun(m: RemoteModifier) = use(LocalDensity)

context(d: Dp)
@Composable
@RemoteComposable
fun topFunDp(a: Int, m: RemoteModifier) { use(LocalDensity) }

context(d: Int)
@Composable
@RemoteComposable
private fun Dp.topFunExt(a: Int = 1, m: RemoteModifier = RemoteModifier) { use(LocalDensity) }

class In {
    context(d: Int)
    val a: Any
        @Composable @RemoteComposable get() = LocalDensity

    context(d: Dp)
    val b: Any
        @Composable @RemoteComposable get() = LocalDensity

    context(d: Dp)
    @Composable @RemoteComposable
    fun c(m: RemoteModifier) = use(LocalDensity)

    context(LocalDensity: Int)
    val shadow: Any
        @Composable @RemoteComposable get() = LocalDensity

    companion object {
        context(d: Int)
        @JvmStatic
        val a: Any
            @Composable @RemoteComposable get() = LocalDensity

        @JvmStatic
        context(d: Int)
        val a2: Any
            @Composable @RemoteComposable get() = LocalContext

        context(d: Int, e: Dp)
        @JvmStatic
        @Composable @RemoteComposable
        fun c(m: RemoteModifier) = use(LocalDensity)

        context(d: List<Dp>, e: RemoteModifier)
        @JvmStatic
        @Composable @RemoteComposable
        fun d(m: RemoteModifier) = use(LocalDensity)
    }
}

interface Inter {
    context(d: Int)
    val a: Any
        @Composable @RemoteComposable get() = LocalDensity
    context(d: Int)
    @Composable @RemoteComposable
    fun b(m: RemoteModifier)
}

@Composable
@RemoteComposable
fun Local() {
    context(LocalDensity: Int)
    fun inner() = use(LocalDensity, LocalContext)
    context(LocalDensity: Int)
    fun inner2(a: Any = LocalDensity) { run { use(LocalDensity) } }
    withCtx { use(LocalDensity) }
    context(1) { use(LocalDensity) }
    object {
        context(LocalDensity: Int)
        val x: Any get() = LocalDensity
    }
}

fun withCtx(f: context(Int) () -> Unit) {}

class OwnCompanion {
    companion object {
        object LocalDensity
        class LocalContext { companion object }
    }
    @Composable
    @RemoteComposable
    fun f() { use(LocalDensity); use(LocalContext) }
}
