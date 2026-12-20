package fixtures.unboundednestedlazylayout

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Suppress("UnboundedNestedLazyLayout")
@Composable
fun Suppressed() {
    Column(Modifier.verticalScroll(rememberScrollState())) {
        LazyColumn {}
    }
}
