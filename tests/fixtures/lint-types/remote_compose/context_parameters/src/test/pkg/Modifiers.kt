package test.ctx

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp

// UAST lists the context parameters of a function before the others.

fun use(vararg any: Any?) {}

context(mod: RemoteModifier)
@Composable
@RemoteComposable
fun One(m: RemoteModifier) {
}

context(mod: RemoteModifier)
@Composable
@RemoteComposable
fun Two(modifier: RemoteModifier = RemoteModifier) {
}

context(a: Int)
@Composable
@RemoteComposable
fun Three(b: Int = 1, modifier: RemoteModifier = RemoteModifier) {
}

context(_: RemoteModifier)
@Composable
@RemoteComposable
fun Four(modifier: RemoteModifier = RemoteModifier.Companion) {
}

context(LocalDensity: Int)
@Composable
@RemoteComposable
fun Five() {
    use(LocalDensity)
    use(LocalContext)
}

context(mod: RemoteModifier)
@Composable
@RemoteComposable
fun None() {
}

class Has {
    companion object {
        context(d: Dp)
        @JvmStatic
        @Composable
        @RemoteComposable
        fun st(m: RemoteModifier) {
            use(LocalDensity)
        }

        context(d: Int)
        @JvmStatic
        @Composable
        @RemoteComposable
        fun st2(m: RemoteModifier) {
            use(LocalDensity)
        }

        context(d: Dp)
        @JvmStatic
        val st3: Any
            @Composable
            @RemoteComposable
            get() = LocalDensity
    }
}
