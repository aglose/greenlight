package own

fun lists(xs: List<String>): List<Int> = xs.mapNotNull { it.toIntOrNull() }

fun sequences(xs: Sequence<String>): Sequence<Int> = xs.mapNotNull { it.toIntOrNull() }

fun arrays(xs: Array<String>): List<Int> = xs.mapNotNull { it.toIntOrNull() }

fun maps(xs: Map<String, String>): List<Int> = xs.mapNotNull { it.value.toIntOrNull() }

fun references(xs: List<String>): List<Int> = xs.mapNotNull(String::toIntOrNull)

fun named(xs: List<String>): List<Int> = xs.mapNotNull(transform = { it.toIntOrNull() })

fun safeCalls(xs: List<String>?): List<Int>? = xs?.mapNotNull { it.toIntOrNull() }

fun explicitReceiver(xs: List<String>): List<Int> = with(xs) { this.mapNotNull { it.toIntOrNull() } }

fun multiline(xs: List<String>): Int = xs
    .mapNotNull { it.toIntOrNull() }
    .size

fun nested(xs: List<List<String>>): List<Int> = xs.mapNotNull { ys -> ys.mapNotNull { it.toIntOrNull() }.firstOrNull() }

fun chained(xs: List<String>): List<Int> = xs.map { it.trim() }.mapNotNull { it.toIntOrNull() }.map { it * 2 }
