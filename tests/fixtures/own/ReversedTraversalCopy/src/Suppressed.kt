package fixtures.reversedtraversalcopy.suppressed

@Suppress("ReversedTraversalCopy")
fun byId(xs: List<Int>) {
    xs.map { it + 1 }.reversed().forEach { println(it) }
}

@Suppress("greenlight:ReversedTraversalCopy")
fun byPrefixedId(xs: List<Int>) {
    xs.map { it + 1 }.reversed().forEach { println(it) }
}

@Suppress("collections")
fun bySet(xs: List<Int>) {
    xs.map { it + 1 }.reversed().forEach { println(it) }
}

@Suppress("collections:ReversedTraversalCopy")
fun bySetAndId(xs: List<Int>) {
    xs.map { it + 1 }.reversed().forEach { println(it) }
}

@Suppress("all")
fun byAll(xs: List<Int>) {
    xs.map { it + 1 }.reversed().forEach { println(it) }
}

// Not names of this rule: reported.
@Suppress("detekt:ReversedTraversalCopy", "algorithms", "reversedtraversalcopy")
fun notSuppressed(xs: List<Int>) {
    xs.map { it + 1 }.reversed().forEach { println(it) }
}
