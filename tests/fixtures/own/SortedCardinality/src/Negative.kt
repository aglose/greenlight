package fixtures.sortedcardinality

// Sorted list is actually used.
fun firstSorted(names: List<String>): String? = names.sorted().firstOrNull()

// Count with predicate could inspect order if stateful, skip non-0-arg count.
fun countWithPred(names: List<String>): Int = names.sorted().count { it.isNotEmpty() }

// Already unsorted.
fun already(names: List<String>): Int = names.size

// Sorting a Sequence forces full traversal whereas any() short-circuits.
fun seqAny(xs: Sequence<Int>): Boolean = xs.sorted().any()
