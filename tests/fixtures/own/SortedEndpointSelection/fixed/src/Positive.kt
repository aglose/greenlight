package fixtures.sortedendpointselection.positive

data class Task(val title: String, val priority: Int, val due: Long, val score: Double)

fun soonest(tasks: Collection<Task>): Task? = tasks.minByOrNull { it.due } // EXPECT

fun top(tasks: List<Task>): Task? = tasks.maxByOrNull { it.priority } // EXPECT

fun largestName(xs: Set<String>): String? = xs.maxOrNull() // EXPECT

fun fromSequence(tasks: Sequence<Task>): Task? = tasks.minByOrNull { it.title } // EXPECT

fun byReference(tasks: List<Task>): Task? = tasks.minByOrNull(Task::due) // EXPECT

fun keyExpression(tasks: List<Task>): Task? = tasks.minByOrNull { t -> -t.priority * 2 } // EXPECT

fun smallestLastOrNull(xs: List<Char>): Char? = xs.minOrNull() // EXPECT

fun multiline(tasks: List<Task>): Task? =
    tasks
        .minByOrNull { it.due }
