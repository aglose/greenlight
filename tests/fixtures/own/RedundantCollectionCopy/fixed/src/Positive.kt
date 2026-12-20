package fixtures.redundantcollectioncopy

fun copyAsSet(xs: Iterable<String>): Set<String> = xs.toSet()

fun copyMut(xs: List<Int>): MutableList<Int> = xs.toMutableList()

fun doubleMut(xs: List<Int>): List<Int> = xs.toList()

fun setMut(xs: Set<String>): MutableSet<String> = xs.toMutableSet()
