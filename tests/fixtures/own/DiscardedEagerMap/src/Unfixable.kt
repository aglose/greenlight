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

// Reported, no edit: forEach here is the project's own.
fun List<String>.forEach(f: (String) -> Unit) { for (x in this) f(x.trim()) }
fun shadowed(xs: List<String>) {
    xs.map { println(it) }
}
