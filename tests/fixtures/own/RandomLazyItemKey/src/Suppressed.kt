package fixtures.randomlazyitemkey

import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import java.util.UUID

@Suppress("RandomLazyItemKey")
@Composable
fun Suppressed(names: List<String>) {
    LazyColumn {
        items(names, key = { UUID.randomUUID() }) {}
    }
}
