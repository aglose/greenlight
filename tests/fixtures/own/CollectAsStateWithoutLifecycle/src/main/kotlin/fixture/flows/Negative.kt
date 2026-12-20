package fixture.flows

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import fixture.flows.PreviewLightDark as Demo
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.flowOf

data class HomeState(val title: String)

class Repo {
    val state: StateFlow<String> = MutableStateFlow("")
    fun user(id: String): Flow<String?> = flowOf(id)
}

annotation class PreviewLightDark

class HomePresenter(private val repo: Repo) {
    // presenter: returns a value
    @Composable
    fun present(): HomeState {
        val t by repo.state.collectAsState()
        return HomeState(t)
    }
}

// returns a value (expression body)
@Composable
fun rememberUser(repo: Repo, id: String): State<String?> = remember(id) { repo.user(id) }.collectAsState(null)

@Composable
fun Negatives(repo: Repo, listState: LazyListState, flow: Flow<Int>) {
    // explicit context
    val a by flow.collectAsState(0, context = Dispatchers.Default)
    // composition-owned snapshotFlow
    val b by remember { snapshotFlow { listState.firstVisibleItemIndex } }.collectAsState(0)
    // composition-owned flowOf
    val c by flowOf(1).collectAsState(0)
    // already lifecycle-aware
    val d by repo.state.collectAsStateWithLifecycle()
    // remembered holder
    val holder = remember { MutableStateFlow(3) }
    val e by holder.collectAsState()
    Text("$a $b $c $d $e")
}

@PreviewLightDark
@Composable
fun PreviewNeg() {
    // preview
    val p by MutableStateFlow("x").collectAsState()
    Text(p)
}

// wrapper returning State: rule 7
@Composable
fun <T> StateFlow<T>.collectTagged(tag: String): State<T> = this.collectAsState()

// The project's own `collectAsState`, of another package.
@Composable
fun Own(repo: Repo) {
    val s by repo.state.collectAsStateOwn()
    Text(s)
}

@Composable
fun <T> StateFlow<T>.collectAsStateOwn(): State<T> = collectAsStateWithLifecycle()

// Review 43: a preview annotation through an import alias.
@Demo
@Composable
fun AliasedPreview(f: StateFlow<Int>) {
    val x by f.collectAsState()
    Text("$x")
}
