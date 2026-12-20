package fixture.lazykey

import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue

@Suppress("LazyItemsWithoutKey")
@Composable
fun ById(notes: List<Note>) {
    LazyColumn { items(notes) { var open by rememberSaveable { mutableStateOf(false) }; Text("$open") } }
}

@Suppress("greenlight:LazyItemsWithoutKey")
@Composable
fun ByPrefixedId(notes: List<Note>) {
    LazyColumn { items(notes) { var open by rememberSaveable { mutableStateOf(false) }; Text("$open") } }
}

@Suppress("compose-performance")
@Composable
fun BySet(notes: List<Note>) {
    LazyColumn { items(notes) { var open by rememberSaveable { mutableStateOf(false) }; Text("$open") } }
}

@Suppress("AnimatedValueReadInComposition")
@Composable
fun NotSuppressed(notes: List<Note>) {
    LazyColumn { items(notes) { var open by rememberSaveable { mutableStateOf(false) }; Text("$open") } }
}
