package fixture.lazykey

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier

data class Note(val id: Long, val title: String)

class Untitled(val name: String)

class Hidden(private val id: Int, val title: String)

@Composable
fun Expandable(notes: List<Note>) {
    LazyColumn {
        items(notes) { note -> // EXPECT (fix: key = { it.id })
            var expanded by rememberSaveable { mutableStateOf(false) }
            Text(if (expanded) note.title else "…")
        }
    }
}

@Composable
fun Checked(notes: List<Note>) {
    LazyColumn {
        itemsIndexed(notes) { _, note -> // EXPECT (fix: key = { _, item -> item.id })
            var checked by remember { mutableStateOf(false) }
            Checkbox(checked = checked, onCheckedChange = { checked = it })
            Text(note.title)
        }
    }
}

@Composable
fun Animated(notes: List<Untitled>) {
    LazyColumn {
        items(notes) { note -> // EXPECT (no fix: no `id`)
            Text(note.name, Modifier.animateItem())
        }
    }
}

@Composable
fun Grid(notes: Array<Note>) {
    LazyVerticalGrid(columns = GridCells.Fixed(2)) {
        items(notes) { note -> // EXPECT
            val offset = remember { Animatable(0f) }
            Text(note.title + offset.value)
        }
    }
}

@Composable
private fun EditableRow(note: Note) {
    val field = rememberTextFieldState()
    Text(note.title + field.text)
}

@Composable
fun Editable(notes: List<Note>) {
    LazyRow {
        items(notes, key = null) { note -> // EXPECT (fix: the null becomes the key)
            EditableRow(note)
        }
    }
}

// The specification's case: the list passed by name. Silent: the member `items(count: Int, …)`
// takes no parameter `items`, so whether the content lambda is composable is not known.
@Composable
fun EditableNamed(notes: List<Note>) {
    LazyRow {
        items(items = notes, key = null) { note ->
            EditableRow(note)
        }
    }
}

// A helper of the lazy DSL: the `items` call is not in composition, its content is.
fun androidx.compose.foundation.lazy.LazyListScope.noteRows(notes: List<Note>) {
    items(notes) { note -> // EXPECT
        var expanded by rememberSaveable { mutableStateOf(false) }
        Text(if (expanded) note.title else "…")
    }
}

// Review 24: the element's `id` is private: reported, but no `key = { it.id }` edit.
@Composable
fun HiddenIds(rows: List<Hidden>) {
    LazyColumn {
        items(rows) { row -> // EXPECT (no fix: `id` is private)
            var open by remember { mutableStateOf(false) }
            Text(if (open) row.title else "…")
        }
    }
}
