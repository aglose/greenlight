package fixture.backwards

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue

@Suppress("BackwardsStateIncrement")
@Composable
fun ById() {
    var n by remember { mutableIntStateOf(0) }
    Text("$n")
    n++
}

@Suppress("greenlight:BackwardsStateIncrement")
@Composable
fun ByPrefixedId() {
    var n by remember { mutableIntStateOf(0) }
    Text("$n")
    n++
}

@Suppress("compose-performance")
@Composable
fun BySet() {
    var n by remember { mutableIntStateOf(0) }
    Text("$n")
    n++
}

@Suppress("UnrememberedMutableState")
@Composable
fun NotSuppressed() {
    var n by remember { mutableIntStateOf(0) }
    Text("$n")
    n++
}
