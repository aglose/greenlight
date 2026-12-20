package fixtures.unstablecomposableparameter

import androidx.compose.runtime.Composable
import java.util.Date

data class MutableFilter(var query: String)
data class ListHolder(val tags: List<String>)
data class JavaHolder(val createdAt: Date)
data class Node(val id: String, val child: Pair<String, Node>?)

@Composable
fun BadMutable(filter: MutableFilter) {}

@Composable
fun BadListField(holder: ListHolder) {}

@Composable
fun BadJava(holder: JavaHolder) {}

@Composable
fun BadPair(p: Pair<String, List<Int>>) {}

@Composable
fun BadCycle(node: Node) {}
