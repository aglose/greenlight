package fixtures.sortedcardinality

@Suppress("SortedCardinality")
fun suppressed(names: List<String>): Int = names.sorted().size
