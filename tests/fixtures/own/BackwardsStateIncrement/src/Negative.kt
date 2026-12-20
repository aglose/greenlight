package fixture.backwards

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.SnapshotMutationPolicy
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue

class Vm { var count = 0 }

@Composable
fun Negatives(vm: Vm, other: Int, show: Boolean) {
    var a by remember { mutableIntStateOf(0) }
    Button(onClick = { a++ }) { Text("$a") }          // event lambda
    var b by remember { mutableIntStateOf(0) }
    b++                                               // write before read
    Text("$b")
    var c by remember { mutableIntStateOf(0) }
    Text("$c")
    if (c == 0) c = 1                                 // conditional, converges
    var d by remember { mutableIntStateOf(0) }
    Text("$d")
    SideEffect { d++ }                                // effect
    LaunchedEffect(Unit) { d++ }                      // coroutine
    var e by remember { mutableIntStateOf(0) }
    Text("$e")
    Column { e++ }                                    // content lambda: excluded
    Text("${vm.count}")
    vm.count++                                        // not a remembered holder
    val s = remember { mutableStateOf(0) }
    Text("${s.value}")
    s.value = 5                                       // constant write, converges
    val t = remember { mutableStateOf(0) }
    Text("${t.value}")
    t.value = t.value + other                         // other may be 0
    val p = remember { mutableIntStateOf(0) }
    val q = remember { mutableIntStateOf(0) }
    Text("${p.intValue}")
    q.intValue++                                      // different holder, q not read
    val dv = remember { derivedStateOf { p.intValue * 2 } }
    Text("${dv.value}")                               // not a mutable factory
    var g by remember { mutableIntStateOf(0) }
    Text("$g")
    try { g++ } finally { }                           // inside try: excluded
    var i by remember { mutableIntStateOf(0) }
    if (show) Text("$i")                              // read only in a branch
    i++
    var j by remember { mutableIntStateOf(0) }
    Text("$j")
    j += 0                                            // adds zero
}

fun notComposable() {
    val c = mutableIntStateOf(0)
    println(c.intValue)
    c.intValue++                                      // not composable, not remembered
}

@Composable
fun AfterThrow(n0: Int) {
    var n by remember { mutableIntStateOf(n0) }
    Text("$n")
    error("stop")
    n++                                               // never reached
}

// Review 39: the exit depends on the state, so the loop stops after one more pass.
@Composable
fun Once() {
    var n by remember { mutableIntStateOf(0) }
    Text("$n")
    if (n >= 1) return
    n++
}

// The same through a local: the condition reads something other than parameters.
@Composable
fun OnceThroughLocal() {
    var n by remember { mutableIntStateOf(0) }
    Text("$n")
    val done = n >= 1
    if (done) return
    n++
}

// Review 40: a Float (or Double) increment can round back to the same value.
@Composable
fun Big() {
    val n = remember { mutableFloatStateOf(16777216f) }
    Text("${n.floatValue}")
    n.floatValue++
}

@Composable
fun BigDouble() {
    var d by remember { mutableDoubleStateOf(1.0) }
    Text("$d")
    d += 1.0
}

@Composable
fun FloatState() {
    var f by remember { mutableStateOf(1f) }
    Text("$f")
    f -= 0.5f
}

// Review 41: an explicit policy may take every change as equivalent.
@Composable
fun Policy() {
    val n = remember {
        mutableStateOf(0, object : SnapshotMutationPolicy<Int> {
            override fun equivalent(a: Int, b: Int): Boolean = true
        })
    }
    Text("${n.value}")
    n.value++
}

// The exit's condition calls an overloaded `!` of a project type, which reads state: the first
// pass closes the gate, and the next returns before the write.
class Gate {
    var done by mutableStateOf(true)

    operator fun not() = !done
}

@Composable
fun Once(gate: Gate) {
    var n by remember { mutableIntStateOf(0) }
    Text("$n")
    if (!gate) return
    gate.done = false
    n++
}
