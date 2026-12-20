package fixture.flows

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.lifecycle.ViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.map

class HomeViewModel : ViewModel() {
    val title: StateFlow<String> = MutableStateFlow("")
    val count: Flow<Int> = MutableStateFlow(0)
}

@Composable
fun Home(vm: HomeViewModel) {
    val title by vm.title.collectAsState() // EXPECT
    val count by vm.count.collectAsState(initial = 0) // EXPECT (fix: initialValue =)
    Text("$title $count")
}

@Composable
fun Mapped(vm: HomeViewModel) {
    val upper by remember(vm) { vm.title.map { it.uppercase() } }.collectAsState("") // EXPECT
    Text(upper)
}

@Composable
fun Unit2(vm: HomeViewModel): Unit {
    val t by vm.title.collectAsState() // EXPECT
    Text(t)
}

class MainActivity : ComponentActivity() {
    private val vm = HomeViewModel()
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            val t by vm.title.collectAsState() // EXPECT
            Text(t)
        }
    }
}
