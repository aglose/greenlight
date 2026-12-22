package test.destr

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

// The property that a name-based destructuring reads is no reference to UAST, and it does not have
// the `if` of a `when` branch.

fun use(vararg any: Any?) {}
class P(val LocalDensity: Int, val second: Int)

@Composable
@RemoteComposable
fun Named(p: P) {
    val (a = LocalDensity, b = second) = p
    use(a, b, LocalContext)
}

@Composable
@RemoteComposable
fun NamedVal(p: P) {
    (val a = LocalDensity, val b = second) = p
    use(a, b, LocalContext)
}

@Composable
@RemoteComposable
fun NamedShadow(p: P) {
    val (LocalContext = LocalDensity) = p
    use(LocalContext)
}

@Composable
@RemoteComposable
fun NamedLambda(p: P) {
    listOf(p).forEach { (a = LocalDensity) -> use(a) }
    listOf(p).forEach { (LocalContext = LocalDensity) -> use(LocalContext) }
    for ((a = LocalDensity) in listOf(p)) use(a)
    for ((LocalContext = second) in listOf(p)) use(LocalContext)
}

@Composable
@RemoteComposable
fun Guard(p: Any) {
    when (p) {
        is Int if LocalDensity == 1 -> use(LocalContext)
        else -> {}
    }
    use($$"a $LocalDensity $$LocalDensity")
}
