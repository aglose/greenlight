package fixtures.sortedendpointselection.unfixable

data class Task(val priority: Int)

// Reported, no edit: a comment between the sort and firstOrNull.
fun commented(tasks: List<Task>): Task? = tasks.sortedBy { it.priority } // lowest
    .firstOrNull()

// Reported, no edit: `.` then `?.`.
fun mixed(tasks: List<Task>): Task? = tasks.sortedBy { it.priority }?.firstOrNull()

// Reported, no edit: an implicit receiver.
fun List<Task>.implicit(): Task? = sortedBy { it.priority }.firstOrNull()

// The file declares its own minByOrNull for lists of tasks: the rename would call it.
fun List<Task>.minByOrNull(selector: (Task) -> Int): Task? = lastOrNull()

fun shadowed(tasks: List<Task>): Task? = tasks.sortedBy { it.priority }.firstOrNull()
