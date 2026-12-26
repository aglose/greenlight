package sorting

fun lazy(xs: Sequence<Int>) = xs.distinct().sorted()
fun keys(xs: List<Int>) = xs.distinctBy { it / 10 }.sorted()
fun array(xs: Array<String>) = xs.distinct().sorted()
fun primitive(xs: IntArray) = xs.distinct().sorted()
fun safe(xs: List<Int>?) = xs?.distinct()?.sorted()
fun converted(xs: List<Int>) = xs.distinct().map { -it }.sorted()
fun explicit(xs: List<Int>) = xs.distinct<Int>().sorted()
fun explicitSort(xs: List<Int>) = xs.distinct().sorted<Int>()
fun comparator(xs: List<Int>) = xs.distinct().sortedWith(reverseOrder())
fun stored(xs: List<Int>): List<Int> {
    val unique = xs.distinct()
    return unique.sorted()
}

// Give the rules that can remove the sort priority.
fun size(xs: List<Int>) = xs.distinct().sorted().size
fun count(xs: List<Int>) = xs.distinct().sortedDescending().count()
fun empty(xs: List<Int>) = xs.distinct().sorted().isEmpty()
fun first(xs: List<Int>) = xs.distinct().sorted().first()
fun last(xs: List<Int>) = xs.distinct().sortedDescending().lastOrNull()
fun minimum(xs: List<Int>) = xs.distinct().sortedBy { it }.firstOrNull()
