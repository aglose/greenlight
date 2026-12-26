package sorting

fun order(xs: List<Int>) = xs.distinct().sorted()
fun reverse(xs: Collection<Int>) = xs.distinct().sortedDescending()
fun ties(xs: List<String>) = xs.distinct().sortedBy { it.length }
fun longest(xs: Iterable<String>) = xs.distinct().sortedByDescending { it.length }
