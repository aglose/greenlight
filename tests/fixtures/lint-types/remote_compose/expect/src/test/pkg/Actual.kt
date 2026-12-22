package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

@Composable
@RemoteComposable
actual fun OnlyExpect(m: RemoteModifier, density: Any) {
    println(LocalDensity)
}

actual class ExpectedClass {
    @Composable
    @RemoteComposable
    actual fun Method(m: RemoteModifier, density: Any) {
        println(LocalDensity)
    }
}
