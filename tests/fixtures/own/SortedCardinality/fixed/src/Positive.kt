package fixtures.sortedcardinality

fun countUsers(names: List<String>): Int = names.size

fun hasAny(names: List<String>): Boolean = names.isNotEmpty()

fun emptyCheck(xs: Set<Int>): Boolean = xs.isEmpty()
