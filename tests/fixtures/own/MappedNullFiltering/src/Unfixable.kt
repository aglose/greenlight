package own

// Reported, but the edit would break or lose something: no fix.

fun labelled(xs: List<String>): List<Int> = xs.map { if (it.isEmpty()) return@map null else it.toIntOrNull() }.filterNotNull()

fun commented(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() } // keep this
    .filterNotNull()

fun typeArguments(xs: List<String>): List<Int> = xs.map<String, Int?> { it.toIntOrNull() }.filterNotNull()
