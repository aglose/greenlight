package own.shadowed

// The project's own `map` in this package wins over the standard library's.
fun <T, R> Iterable<T>.map(transform: (T) -> R): List<R> = toList().let { list -> List(list.size) { transform(list[it]) } }

fun shadowed(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() }.filterNotNull()
