package fixtures.discardedeagermap.shadowed

// Silent: forEach here is the project's own, so the name the message gives would not mean the
// standard library's function.
fun List<String>.forEach(f: (String) -> Unit) { for (x in this) f(x.trim()) }

fun shadowed(xs: List<String>) {
    xs.map { println(it) }
}
