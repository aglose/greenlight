package fixtures.sortedendpointselection.unfixable

data class Task(val priority: Int)

// Reported, no edit: a comment between the sort and firstOrNull.
fun commented(tasks: List<Task>): Task? = tasks.sortedBy { it.priority } // lowest
    .firstOrNull()

// Reported, no edit: `.` then `?.`.
fun mixed(tasks: List<Task>): Task? = tasks.sortedBy { it.priority }?.firstOrNull()

// Reported, no edit: a class's own `compareTo` (the sort and the scan call it in another order).
class Version(val n: Int) : Comparable<Version> {
    override fun compareTo(other: Version): Int = n.compareTo(other.n)
}

fun newest(versions: List<Version>): Version? = versions.sorted().firstOrNull()

// Reported, no edit: of equal strings the sort puts the last one last, `maxOrNull()` keeps the
// first (another reference).
fun lastName(names: List<String>): String? = names.sorted().lastOrNull()

// Reported, no edit: a key of a class type.
fun byVersion(tasks: List<Pair<Version, Int>>): Pair<Version, Int>? = tasks.sortedBy { it.first }.firstOrNull()

// Reported, no edit: a getter the project writes runs in another order in the scan.
class Row(val id: Int) {
    val rank: Int get() = id * 2
}

fun best(rows: List<Row>): Row? = rows.sortedBy { it.rank }.firstOrNull()

fun bestByReference(rows: List<Row>): Row? = rows.sortedBy(Row::rank).firstOrNull()

// Reported, no edit: a `last` row of natural order. Of equal elements the sort puts the last one
// there and `maxOrNull()`/`minOrNull()` keep the first: another boxed `Int` (`===` tells).
fun largestBoxed(xs: List<Int>): Any? = xs.sorted().lastOrNull()

fun smallestLastOrNull(xs: List<Char>): Char? = xs.sortedDescending().lastOrNull()
