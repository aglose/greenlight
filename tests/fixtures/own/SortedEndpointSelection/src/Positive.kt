package fixtures.sortedendpointselection.positive

data class Task(val title: String, val priority: Int, val due: Long, val score: Double)

fun soonest(tasks: Collection<Task>): Task? = tasks.sortedBy { it.due }.firstOrNull() // EXPECT

fun top(tasks: List<Task>): Task? = tasks.sortedByDescending { it.priority }.firstOrNull() // EXPECT

fun largestName(xs: Set<String>): String? = xs.sortedDescending().firstOrNull() // EXPECT

fun fromSequence(tasks: Sequence<Task>): Task? = tasks.sortedBy { it.title }.firstOrNull() // EXPECT

fun byReference(tasks: List<Task>): Task? = tasks.sortedBy(Task::due).firstOrNull() // EXPECT

fun keyExpression(tasks: List<Task>): Task? = tasks.sortedBy { t -> -t.priority * 2 }.firstOrNull() // EXPECT

fun smallestLastOrNull(xs: List<Char>): Char? = xs.sortedDescending().lastOrNull() // EXPECT

fun multiline(tasks: List<Task>): Task? =
    tasks
        .sortedBy { it.due }
        .firstOrNull()
