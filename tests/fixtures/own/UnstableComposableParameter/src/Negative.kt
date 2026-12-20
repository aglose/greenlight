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

// Inherited @Immutable from sealed interface makes implementing data class stable.
@Immutable
sealed interface Content
data class Poll(val answers: List<String>) : Content
@Composable
fun PollView(poll: Poll) {}

// Finite nested generic instantiation is NOT a recursive cycle.
class Boxed<T>(val value: T)
@Composable
fun NestedGeneric(x: Boxed<Boxed<Int>>) {}

// Expression-bodied composable with inferred non-Unit return is not restartable/skippable.
@Composable
fun ExprCount(xs: List<Int>) = xs.size
