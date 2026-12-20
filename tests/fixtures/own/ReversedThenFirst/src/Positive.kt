package fixtures.reversedthenfirst.positive

data class Event(val roomId: String, val avatar: String?, val read: Boolean)

fun newestWithAvatar(events: List<Event>): Event? =
    events.reversed().firstOrNull { it.avatar != null } // EXPECT
        ?: events.reversed().firstOrNull() // EXPECT

fun newest(events: List<Event>): Event = events.reversed().first() // EXPECT

fun newestUnread(events: MutableList<Event>): Event? = events.reversed().find { e -> !e.read && e.avatar == null } // EXPECT

fun newestOrNull(events: List<Event>?): Event? = events?.reversed()?.firstOrNull() // EXPECT

fun anyPredicateOnFresh(events: List<Event>): String? = events.map { it.roomId }.reversed().firstOrNull { it.startsWith("!") } // EXPECT

fun nullable(xs: List<String?>): String? = xs.reversed().firstOrNull { it != null } // EXPECT
