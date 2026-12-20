package fixtures.reversedthenfirst.shadowed

data class Event(val avatar: String?)

// Silent: lastOrNull here is the project's own, so the advice would not mean the standard
// library's function.
fun <T> List<T>.lastOrNull(): T? = if (isEmpty()) null else get(0)

fun shadowed(events: List<Event>): Event? = events.reversed().firstOrNull()

// Silent: a local lastOrNull.
fun local(xs: List<Int>): Int? {
    fun List<Int>.lastOrNull() = 99
    return xs.reversed().firstOrNull()
}
