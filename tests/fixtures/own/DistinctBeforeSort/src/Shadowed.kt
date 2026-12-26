package sorting.shadow

fun List<Int>.toMutableSet() = setOf(0)
fun MutableSet<Int>.sorted() = listOf(0)
fun differentSet(xs: List<Int>) = xs.distinct().sortedDescending()
fun differentSort(xs: Collection<Int>) = xs.distinct().sorted()
