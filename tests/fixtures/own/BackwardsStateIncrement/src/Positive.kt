package fixture.backwards

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue

@Composable
fun A() {
    var count by remember { mutableIntStateOf(0) }
    Text("$count")
    count++ // EXPECT
}

@Composable
fun B() {
    val n = remember { mutableIntStateOf(0) }
    Text(n.intValue.toString())
    n.intValue += 2 // EXPECT
}

@Composable
fun C() {
    var on by rememberSaveable { mutableStateOf(false) }
    Text(if (on) "on" else "off")
    on = !on // EXPECT
}

@Composable
fun D() {
    val t = remember { mutableLongStateOf(0L) }
    Text("${t.longValue}")
    t.longValue = t.longValue + 1L // EXPECT
}

@Composable
fun E() {
    var f by remember { mutableIntStateOf(1) }
    val label = "f=$f"
    Text(label)
    f -= 2 // EXPECT
}

@Composable
fun F() {
    val s = remember { mutableStateOf(0) }
    Text(text = s.value.toString())
    --s.value // EXPECT
}

// A conditional return before the write: whenever the write runs, it loops.
@Composable
fun AfterReturn(stop: Boolean) {
    var n by remember { mutableIntStateOf(0) }
    Text("$n")
    if (stop) return
    n++ // EXPECT
}

// Built-in operators on primitive parameters: the exit does not depend on state.
@Composable
fun AfterComparison(limit: Int, on: Boolean) {
    var n by remember { mutableIntStateOf(0) }
    Text("$n")
    if (!on || limit < 0) return
    n++ // EXPECT
}
