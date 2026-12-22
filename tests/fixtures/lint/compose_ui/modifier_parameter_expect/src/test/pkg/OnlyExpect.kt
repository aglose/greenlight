package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

// Without another function, property or type alias the file has no facade class, and UAST no method.
@Composable
expect fun OnlyExpect(m: Modifier = Modifier)

expect val onlyExpect: Any

class Other {
    @Composable
    fun Method(m: Modifier = Modifier) {
    }
}
