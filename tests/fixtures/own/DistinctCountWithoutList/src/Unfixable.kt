package fixtures.distinctcountwithoutlist.unfixable

// Reported, no edit: toSet here is the project's own.
fun <T> List<T>.toSet(): Set<T> = HashSet(this)

fun shadowed(xs: List<String>): Int = xs.distinct().size
