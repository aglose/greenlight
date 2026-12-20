package own.projectmapnotnull

// Silent: the project's more specific `List<Int>.mapNotNull` would be called instead of the
// standard library's (review item 4).
fun List<Int>.mapNotNull(transform: (Int) -> Int?): List<Int> = listOf(99)

fun f(xs: List<Int>) = xs.map { it + 1 }.filterNotNull()
