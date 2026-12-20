package fixtures.reversedthenfirst.unfixable

data class Event(val avatar: String?)

// Reported, no edit: last { } throws with another message when nothing matches.
fun throwing(events: List<Event>): Event = events.reversed().first { it.avatar != null }

// Reported, no edit: the lambda names its label.
fun labelled(events: List<Event?>): Event? = events.map { it }.reversed().firstOrNull { if (it == null) return@firstOrNull false; it.avatar != null }

// Reported, no edit: a backticked label naming firstOrNull.
fun backticked(events: List<Event?>): Event? = events.map { it }.reversed().firstOrNull { if (it == null) return@`firstOrNull` false; it.avatar != null }
