package fixture.lazykey

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue

@Composable
fun OtherFileRow(n: Note) {
    var x by remember { mutableStateOf(0) }
    Text(n.title + x)
}
