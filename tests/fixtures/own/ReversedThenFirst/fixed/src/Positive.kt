package fixtures.reversedthenfirst.positive

data class Event(val roomId: String, val avatar: String?, val read: Boolean)

fun newestWithAvatar(events: List<Event>): Event? =
    events.lastOrNull { it.avatar != null } // EXPECT
        ?: events.lastOrNull() // EXPECT

fun newest(events: List<Event>): Event = events.last() // EXPECT

fun newestUnread(events: MutableList<Event>): Event? = events.findLast { e -> !e.read && e.avatar == null } // EXPECT

fun newestOrNull(events: List<Event>?): Event? = events?.lastOrNull() // EXPECT

fun anyPredicateOnFresh(events: List<Event>): String? = events.map { it.roomId }.lastOrNull { it.startsWith("!") } // EXPECT

fun nullable(xs: List<String?>): String? = xs.lastOrNull { it != null } // EXPECT
