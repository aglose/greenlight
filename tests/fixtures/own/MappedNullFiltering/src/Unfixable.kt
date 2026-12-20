package own

// Reported, but the edit would break or lose something: no fix.

fun labelled(xs: List<String>): List<Int> = xs.map { if (it.isEmpty()) return@map null else it.toIntOrNull() }.filterNotNull()

fun commented(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() } // keep this
    .filterNotNull()

fun typeArguments(xs: List<String>): List<Int> = xs.map<String, Int?> { it.toIntOrNull() }.filterNotNull()

// A backticked label naming `map` (review item 14).
fun backticked(xs: List<Int>) = xs.map { if (it == 1) return@`map` null else it }.filterNotNull()

// An outer `return@mapNotNull`: renaming the inner `map` would capture it (review item 5).
fun outer(xs: List<Int>): List<Int> = xs.mapNotNull { n ->
    xs.map { if (it == 1) return@mapNotNull null; it + n }.filterNotNull().firstOrNull()
}

// A type argument on filterNotNull widens the result (review item 13).
fun widened(xs: List<Int>): List<Number> = xs.map { it + 1 }.filterNotNull<Number>()
