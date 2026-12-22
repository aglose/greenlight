package test.assign

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

// A name that is assigned to means the property's setter: a `CompositionLocal` has none.

fun use(vararg any: Any?): Any = any
operator fun Any.plus(a: Any): Any = this
operator fun Any.minusAssign(a: Any) {}
operator fun Any.inc(): Any = this
operator fun Any.dec(): Any = this
operator fun Any.set(i: Int, a: Any) {}
operator fun Any.get(i: Int): Any = this

@Composable @RemoteComposable
fun Assignments(any: Any) {
    LocalDensity = any
    LocalDensity = LocalContext
    LocalDensity += any
    LocalDensity -= any
    LocalDensity *= any
    LocalDensity++
    ++LocalDensity
    LocalDensity--
    (LocalDensity) = any
    (LocalDensity) += any
    LocalDensity[0] = any
    LocalDensity[0] += any
    LocalDensity[0]++
    LocalDensity.current = any
    LocalDensity.current += LocalContext
    androidx.compose.ui.platform.LocalDensity = any
    androidx.compose.ui.platform.LocalDensity += any
    androidx.compose.ui.platform.LocalDensity++
    lab@ LocalDensity = any
    @Suppress("x") LocalDensity = any
    run { LocalDensity = any }
    if (any == 1) LocalDensity = any else LocalDensity
    `LocalDensity` = any
    var x = any
    x = LocalDensity
    x += LocalDensity
    LocalDensity == any
    use(LocalDensity = any)
    val y = (LocalDensity = any)
    LocalDensity!! = any
    LocalDensity?.current = any
    a.LocalDensity = any
    any.LocalDensity = LocalContext
    ((LocalDensity)) = any
    lab@ (LocalDensity) = any
    (lab@ LocalDensity) = any
    (androidx.compose.ui.platform.LocalDensity) = any
    (any ?: LocalDensity) = any
    (LocalDensity as Any) = any
    (if (any == 1) LocalDensity else LocalContext) = any
    @Suppress("x") (LocalDensity) = any
    (@Suppress("x") LocalDensity) += any
}

val getter: Any
    @Composable @RemoteComposable get() { LocalDensity = 1; return LocalDensity }
