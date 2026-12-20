package fixtures.distinctcountwithoutlist.shadowed

// Silent: toSet here is the project's own (an extension, then a member), so the advice would not
// mean the standard library's function.
fun <T> List<T>.toSet(): Set<T> = HashSet(this)

fun shadowed(xs: List<String>): Int = xs.distinct().size

class Rows : ArrayList<Int>() {
    fun toSet() = emptySet<Int>()
}

fun member(xs: Rows): Int = xs.distinct().size
