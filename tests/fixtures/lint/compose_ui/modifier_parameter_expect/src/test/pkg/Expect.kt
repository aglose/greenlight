package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Composable
expect fun Expected(m: Modifier = Modifier)

// An `expect` class has no methods to UAST.
expect class ExpectedClass {
    @Composable
    fun Method(m: Modifier = Modifier)

    class Nested {
        @Composable
        fun Method(m: Modifier = Modifier)
    }
}

expect object ExpectedObject {
    @Composable
    fun Method(m: Modifier = Modifier)
}

private const val FACADE = 1
