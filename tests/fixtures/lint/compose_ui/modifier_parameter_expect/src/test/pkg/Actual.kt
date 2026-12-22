package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Composable
actual fun OnlyExpect(m: Modifier) {
}

actual class ExpectedClass {
    @Composable
    actual fun Method(m: Modifier) {
    }
}
