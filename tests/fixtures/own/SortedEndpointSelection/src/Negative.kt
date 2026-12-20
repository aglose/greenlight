package fixtures.sortedendpointselection.negative

data class Task(val title: String, val priority: Int, val due: Long?) : Comparable<Task> {
    override fun compareTo(other: Task): Int = priority.compareTo(other.priority)
}

// Ties: a stable sort's last is the LAST of the equal maxima, maxBy returns the FIRST.
fun lastByKey(tasks: List<Task>): Task = tasks.sortedBy { it.priority }.last()

// Ties again: the last of the equal minima, minBy returns the first.
fun lastDescending(tasks: List<Task>): Task? = tasks.sortedByDescending { it.priority }.lastOrNull()

// Double elements: min() propagates NaN, sorted() puts NaN last (listOf(1.0, NaN).sorted().first() == 1.0).
fun lowest(xs: List<Double>): Double = xs.sorted().first()

// Float elements: same NaN difference.
fun highest(xs: List<Float>): Float = xs.sortedDescending().first()

// Nullable key: sortedBy accepts (T) -> R?, minBy does not.
fun earliest(tasks: List<Task>): Task = tasks.sortedBy { it.due }.first()

// The selector has side effects: sorting calls it about 2 n log n times, minBy n times.
var evaluations = 0
fun counted(tasks: List<Task>): Task = tasks.sortedBy { evaluations++; it.priority }.first()

// The selector calls a function whose purity is unknown.
fun rank(t: Task): Int = t.title.length
fun ranked(tasks: List<Task>): Task? = tasks.sortedBy { rank(it) }.firstOrNull()

// A comparator: out of scope (its call count changes too).
fun withComparator(tasks: List<Task>): Task = tasks.sortedWith(compareBy { it.priority }).first()

// A predicate endpoint.
fun firstMatching(tasks: List<Task>): Task = tasks.sortedBy { it.priority }.first { it.title.isNotEmpty() }

// The sorted list is used again.
fun reused(tasks: List<Task>): Pair<Task, Int> {
    val sorted = tasks.sortedBy { it.priority }
    return sorted.first() to sorted.size
}

// Comparable elements whose equal-comparing values are distinguishable: last() picks a different one.
fun lastComparable(tasks: List<Task>): Task = tasks.sorted().last()

// Not an endpoint call.
fun firstTwo(tasks: List<Task>): List<Task> = tasks.sortedBy { it.priority }.take(2)

// Indexing, not first(): out of scope.
fun indexed(tasks: List<Task>): Task = tasks.sortedBy { it.priority }[0]

// reversed() between: UnnecessaryReversed's business.
fun reversedFirst(tasks: List<Task>): Task = tasks.sortedBy { it.priority }.reversed().first()

// Division in the selector (it may throw), and a nullable property reference.
fun divided(tasks: List<Task>): Task? = tasks.sortedBy { 100 / it.priority }.firstOrNull()

fun byNullableReference(tasks: List<Task>): Task? = tasks.sortedBy(Task::due).firstOrNull()

// Double elements in a DoubleArray.
fun lowestOfArray(xs: DoubleArray): Double? = xs.sorted().firstOrNull()

// A user-defined sortedBy.
class Tasks(private val all: List<Task>) {
    fun sortedBy(f: (Task) -> Int): List<Task> = all.sortedBy(f)
}
fun custom(t: Tasks): Task = t.sortedBy { it.priority }.first()
