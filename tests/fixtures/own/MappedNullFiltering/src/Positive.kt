package own

fun lists(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() }.filterNotNull()

fun sequences(xs: Sequence<String>): Sequence<Int> = xs.map { it.toIntOrNull() }.filterNotNull()

fun arrays(xs: Array<String>): List<Int> = xs.map { it.toIntOrNull() }.filterNotNull()

fun maps(xs: Map<String, String>): List<Int> = xs.map { it.value.toIntOrNull() }.filterNotNull()

fun references(xs: List<String>): List<Int> = xs.map(String::toIntOrNull).filterNotNull()

fun named(xs: List<String>): List<Int> = xs.map(transform = { it.toIntOrNull() }).filterNotNull()

fun safeCalls(xs: List<String>?): List<Int>? = xs?.map { it.toIntOrNull() }?.filterNotNull()

fun explicitReceiver(xs: List<String>): List<Int> = with(xs) { this.map { it.toIntOrNull() }.filterNotNull() }

fun multiline(xs: List<String>): Int = xs
    .map { it.toIntOrNull() }
    .filterNotNull()
    .size

fun nested(xs: List<List<String>>): List<Int> = xs.map { ys -> ys.map { it.toIntOrNull() }.filterNotNull().firstOrNull() }.filterNotNull()

fun chained(xs: List<String>): List<Int> = xs.map { it.trim() }.map { it.toIntOrNull() }.filterNotNull().map { it * 2 }
