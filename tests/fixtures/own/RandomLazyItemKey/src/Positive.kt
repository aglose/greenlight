package fixtures.randomlazyitemkey

import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import java.util.UUID
import kotlin.random.Random

@Composable
fun Feed(names: List<String>) {
    LazyColumn {
        items(names, key = { UUID.randomUUID() }) {}
        items(names, key = { Random.nextInt() }) {}
        item(key = System.nanoTime()) {}
    }
}
