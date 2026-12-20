package fixtures.sortedcardinality

fun countUsers(names: List<String>): Int = names.sorted().size

fun hasAny(names: List<String>): Boolean = names.sortedDescending().isNotEmpty()

fun emptyCheck(xs: Set<Int>): Boolean = xs.sorted().isEmpty()
