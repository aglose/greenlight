package fixture.lazykey

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import fixture.lazykey.PreviewLightDark as Demo

enum class Tab { Home, Search }

annotation class PreviewLightDark

@Composable
fun Negatives(notes: List<Note>, flag: MutableState<Boolean>) {
    val labels = listOf("A", "B", "C")
    LazyColumn {
        // count overload: no item identity
        items(notes.size) { i -> var x by remember { mutableStateOf(i) }; Text("$x") }
        // keyed
        items(notes, key = { it.id }) { var open by rememberSaveable { mutableStateOf(false) }; Text("$open") }
        // stateless row
        items(notes) { Text(it.title) }
        // remembered non-state object
        items(notes) { val src = remember { MutableInteractionSource() }; Text(it.title + src) }
        // keyed rememberSaveable: state follows the data
        items(notes) { var open by rememberSaveable(it.id) { mutableStateOf(false) }; Text("$open") }
        // keyed remember
        itemsIndexed(notes) { _, n -> var open by remember(n) { mutableStateOf(false) }; Text("$open") }
        // state only written in an event lambda
        items(notes) { Button(onClick = { flag.value = true }) { Text(it.title) } }
        // enum entries never reorder
        items(Tab.entries) { var x by remember { mutableStateOf(0) }; Text("$x") }
        // literal list never reorders
        items(labels) { var x by rememberSaveable { mutableStateOf(0) }; Text(it + x) } // review 42: through a local val
        items(listOf("a", "b")) { var x by rememberSaveable { mutableStateOf(0) }; Text(it + x) }
        // stateful callee in another file is not followed
        items(notes) { OtherFileRow(it) }
        // the state is the nested lazy row's items', keyed there
        items(notes) { note ->
            LazyRow { items(notes, key = { it.id }) { var x by remember { mutableStateOf(note.id) }; Text("$x") } }
        }
    }
}

@PreviewLightDark
@Composable
fun PreviewList() {
    // preview data is static
    LazyColumn { items(listOf(Note(1, "a"))) { var x by remember { mutableStateOf(1) }; Text("$x") } }
}

// Review 43's case for this rule: a preview annotation through an import alias.
@Demo
@Composable
fun AliasedPreview(notes: List<Note>) {
    LazyColumn { items(notes) { var x by remember { mutableStateOf(1) }; Text("$x") } }
}
