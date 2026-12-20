package fixtures.discardedeagermap.unfixable

// Reported, no edit: a callable reference.
fun reference(xs: List<String>) {
    xs.map(::println)
}

// Reported, no edit: the lambda names map's label.
fun label(xs: List<String>) {
    xs.map { if (it.isEmpty()) return@map; println(it) }
}

// Reported, no edit: a labelled lambda.
fun labelled(xs: List<String>) {
    xs.map(each@{ if (it.isEmpty()) return@each 0; println(it); 1 })
}

// Reported, no edit: type arguments.
fun typed(xs: List<String>) {
    xs.map<String, Unit> { println(it) }
}

// Reported, no edit: an outer label naming the new name (`return@forEach` would then name the
// new `forEach`'s lambda).
fun outer(xs: List<String>) {
    listOf(0).forEach {
        xs.map { if (it.isEmpty()) return@forEach; println(it) }
        println("done")
    }
}

// Reported, no edit: a backticked label naming map.
fun backticked(xs: List<String>) {
    xs.map { if (it.isEmpty()) return@`map` 0; println(it); 1 }
}
