package fixtures.distinctcountwithoutlist.negative

// A Sequence: distinct is already lazy, toSet() would build a LinkedHashSet for nothing.
fun lazy(xs: List<String>): Int = xs.asSequence().distinct().count()

// distinctBy: a key, not the element.
fun byKey(xs: List<String>): Int = xs.distinctBy { it.lowercase() }.size

// The distinct list is used again.
fun reused(xs: List<String>): String {
    val d = xs.distinct()
    return "${d.size} ${d.firstOrNull()}"
}

// A predicate count.
fun nonEmpty(xs: List<String>): Int = xs.distinct().count { it.isNotEmpty() }

// Already a set.
fun already(xs: List<String>): Int = xs.toSet().size

// Something else follows distinct.
fun sortedSize(xs: List<Int>): Int = xs.distinct().sorted().size

// Not size or count.
fun last(xs: List<Int>): Int = xs.distinct().lastIndex

// A Java stream.
fun stream(xs: List<Int>): Long = xs.stream().distinct().count()

// A user-defined distinct.
class Bag(private val all: List<Int>) {
    fun distinct(): List<Int> = all.toSet().toList()
}
fun custom(b: Bag): Int = b.distinct().size

// CharSequence: no distinct on String; via toList() the list is reused.
fun letters(s: String): List<Char> {
    val d = s.toList().distinct()
    println(d.size)
    return d
}

// Not empty: not size or count (v1).
fun any(xs: List<Int>): Boolean = xs.distinct().isEmpty()
