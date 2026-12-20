package fixtures.unstablecomposableparameter

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.NonRestartableComposable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import java.time.LocalDate

enum class SortOrder { ASC, DESC }

@JvmInline
value class UserId(val raw: Long)

data class StableUser(val id: UserId, val name: String, val order: SortOrder, val pair: Pair<String, Int>, val born: LocalDate)

@Immutable
data class AnnotatedWrapper(val tags: List<String>)

@Immutable
data class SafeNode(val id: String, val child: Pair<String, SafeNode>?)

@Stable
interface UiContract

@Composable
fun GoodAll(user: StableUser, wrapper: AnnotatedWrapper, node: SafeNode, state: State<Int>, contract: UiContract, onClick: () -> Unit) {}

@NonRestartableComposable
@Composable
fun NonRestartable(xs: List<String>) {}

@Composable
inline fun InlineRow(xs: List<String>, content: () -> Unit) { content() }

@Composable
fun ReturnsValue(xs: List<String>): Int = xs.size
