package fixtures.reversedtraversalcopy.shadowed

// Silent: asReversed here is the project's own, so the advice would not mean the standard
// library's function.
fun <T> List<T>.asReversed(): List<T> = this

fun shadowed(xs: List<Int>) {
    for (x in xs.filter { it > 0 }.reversed()) println(x)
}
