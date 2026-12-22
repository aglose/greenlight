package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

@Composable
@RemoteComposable
expect fun Expected(m: RemoteModifier, density: Any = LocalDensity)

// An `expect` class has no methods to UAST.
expect class ExpectedClass {
    @Composable
    @RemoteComposable
    fun Method(m: RemoteModifier, density: Any = LocalDensity)

    class Nested {
        @Composable
        @RemoteComposable
        fun Method(m: RemoteModifier, density: Any = LocalDensity)
    }

    companion object {
        @JvmStatic
        @Composable
        @RemoteComposable
        fun Method(m: RemoteModifier, density: Any = LocalDensity)
    }
}

expect object ExpectedObject {
    @Composable
    @RemoteComposable
    fun Method(m: RemoteModifier, density: Any = LocalDensity)
}

expect val expected: Any
    @Composable
    @RemoteComposable
    get() = LocalDensity

private const val FACADE = 1
