package sorting.custom

fun List<String>.distinct() = listOf("custom")
fun List<Int>.sorted() = this
fun customDistinct(xs: List<String>) = xs.distinct().sortedDescending()
fun customSort(xs: Collection<Int>) = xs.distinct().sorted()
