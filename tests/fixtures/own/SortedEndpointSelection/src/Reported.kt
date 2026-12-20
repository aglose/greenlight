package fixtures.sortedendpointselection.reported

// The `first()`/`last()` rows: reported without an edit (on an empty collection the exception's
// message would change from "List is empty." to none).

data class Task(val title: String, val priority: Int, val due: Long, val score: Double)

fun mostUrgent(tasks: List<Task>): Task = tasks.sortedBy { it.priority }.first() // EXPECT

fun bestScore(tasks: List<Task>): Task = tasks.sortedByDescending { it.score }.first() // EXPECT

fun smallest(xs: List<Int>): Int = xs.sorted().first() // EXPECT

fun largestLast(xs: List<Long>): Long = xs.sorted().last() // EXPECT

fun fromArray(tasks: Array<Task>): Task = tasks.sortedBy { it.priority }.first() // EXPECT
