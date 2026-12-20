package fixtures.randomlazyitemkey

import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import java.util.UUID

data class RowItem(val id: String, val name: String)

@Composable
fun GoodFeed(rows: List<RowItem>) {
    LazyColumn {
        items(rows, key = { it.id }) {}
    }
}

// UUID outside key lambda is fine.
fun newId(): String = UUID.randomUUID().toString()

// Deterministic seeded Random and discarded UUID side effect.
@Composable
fun DeterministicAndDiscarded() {
    LazyColumn {
        item(key = java.util.Random(42).nextInt()) {}
        item(key = "constant".also { println(UUID.randomUUID()) }) {}
    }
}
