package fixtures.reversedthenfirst.unfixable

data class Event(val avatar: String?)

// Reported, no edit: last { } throws with another message when nothing matches.
fun throwing(events: List<Event>): Event = events.reversed().first { it.avatar != null }

// Reported, no edit: the lambda names its label.
fun labelled(events: List<Event?>): Event? = events.map { it }.reversed().firstOrNull { if (it == null) return@firstOrNull false; it.avatar != null }

// Reported, no edit: lastOrNull here is the project's own.
fun <T> List<T>.lastOrNull(): T? = if (isEmpty()) null else get(0)
fun shadowed(events: List<Event>): Event? = events.reversed().firstOrNull()
