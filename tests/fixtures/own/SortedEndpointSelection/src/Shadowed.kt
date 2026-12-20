package fixtures.sortedendpointselection.shadowed

data class Task(val priority: Int)

// Silent: the file declares its own `minByOrNull` for lists of tasks, so the name the message
// gives would not mean the standard library's function.
fun List<Task>.minByOrNull(selector: (Task) -> Int): Task? = lastOrNull()

fun shadowed(tasks: List<Task>): Task? = tasks.sortedBy { it.priority }.firstOrNull()

// Silent: an implicit receiver (the name could bind to a member of the enclosing class).
fun List<Task>.implicit(): Task? = sortedBy { it.priority }.firstOrNull()
