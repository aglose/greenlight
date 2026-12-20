package fixtures.firstsuccessfulprojection

// Already firstNotNullOfOrNull.
fun already(raw: List<String>): Int? = raw.firstNotNullOfOrNull { it.toIntOrNull() }

// Sequence is already lazy.
fun lazy(raw: Sequence<String>): Int? = raw.mapNotNull { it.toIntOrNull() }.firstOrNull()

// firstOrNull with predicate is different.
fun withPredicate(raw: List<String>): Int? = raw.mapNotNull { it.toIntOrNull() }.firstOrNull { it > 0 }
