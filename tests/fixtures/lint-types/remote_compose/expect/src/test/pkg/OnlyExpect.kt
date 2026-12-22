package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

// Without another function, property or type alias the file has no facade class, and UAST no method.

@Composable
@RemoteComposable
expect fun OnlyExpect(m: RemoteModifier, density: Any = LocalDensity)

expect val onlyExpect: Any

class Other {
    @Composable
    @RemoteComposable
    fun Method(m: RemoteModifier, density: Any = LocalDensity) {
    }
}
