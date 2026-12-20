package fixtures.reversedtraversalcopy.negative

// The body removes from the list: the copy is what keeps the loop safe.
fun prune(items: MutableList<Int>) {
    for (x in items.reversed()) if (x < 0) items.remove(x)
}

// A parameter: who else holds (and may change) the list is unknown.
fun param(items: List<String>) {
    items.reversed().forEach { println(it) }
}

// sortedBy then reversed: UnnecessaryReversed's shape (use sortedByDescending).
fun sorted(xs: List<Int>) {
    xs.sortedBy { it }.reversed().forEach { println(it) }
}

// CharSequence.reversed: no asReversed.
fun text(s: String) {
    for (c in s.reversed()) println(c)
}

// Array.reversed: no asReversed on arrays.
fun array(xs: Array<Int>) {
    xs.reversed().forEach { println(it) }
}

// A Set: Iterable.reversed, no asReversed.
fun set(xs: Set<Int>) {
    for (x in setOf(1, 2).reversed()) println(x + xs.size)
}

// An IntProgression: kotlin.ranges.reversed copies nothing.
fun range(n: Int) {
    (0 until n).reversed().forEach { println(it) }
    for (i in listOf(1, 2).indices.reversed()) println(i)
}

// The reversed copy escapes.
fun escapes(xs: List<Int>): List<Int> {
    val r = xs.map { it * 2 }.reversed()
    r.forEach { println(it) }
    return r
}

// The local is used inside the body.
fun usedInside(xs: List<String>) {
    val names = xs.map { it.trim() }
    for (n in names.reversed()) println(n + names.size)
}

// A var: may be reassigned to a shared list.
fun variable(xs: List<String>, shared: MutableList<String>) {
    var names = xs.map { it.trim() }
    if (xs.isEmpty()) names = shared
    for (n in names.reversed()) println(n)
}

// Not a traversal: passed on as a list.
fun smooth(points: List<Int>): Int = points.map { it + 1 }.reversed().size

// A search, not a traversal: lastOrNull { } is the better fix (out of scope).
fun lastNamed(xs: List<String>): String? = xs.map { it.trim() }.reversed().firstOrNull { it.isNotEmpty() }

// A property: someone else may hold and change it.
class Holder(private val items: MutableList<Int>) {
    fun walk() {
        items.reversed().forEach { println(it) }
    }
}

// The companion's own `entries`, a shared mutable list, not the enum's.
enum class Odd {
    A;
    companion object {
        val entries = mutableListOf<Odd>()
    }
}
fun companionEntries() {
    Odd.entries.reversed().forEach { println(it) }
}
