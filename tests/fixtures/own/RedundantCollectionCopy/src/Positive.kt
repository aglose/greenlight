package fixtures.redundantcollectioncopy

fun copyAsSet(xs: Iterable<String>): Set<String> = xs.toList().toSet()

fun copyMut(xs: List<Int>): MutableList<Int> = xs.toList().toMutableList()

fun doubleMut(xs: List<Int>): List<Int> = xs.toMutableList().toList()

fun setMut(xs: Set<String>): MutableSet<String> = xs.toSet().toMutableSet()
