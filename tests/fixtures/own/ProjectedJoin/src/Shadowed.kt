package fixtures.projectedjoin.shadowed

// Silent: a local `joinToString` for lists of ints is what `xs.joinToString { … }` would call.
fun shadowed(xs: List<Int>): String {
    fun List<Int>.joinToString(block: (Int) -> String) = "wrong"
    return xs.map { it.toString() }.joinToString()
}
