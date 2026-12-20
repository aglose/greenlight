package fixtures.discardedeagermap.suppressed

@Suppress("DiscardedEagerMap")
fun byId(xs: List<String>) {
    xs.map { println(it) }
}

@Suppress("greenlight:DiscardedEagerMap")
fun byPrefixedId(xs: List<String>) {
    xs.map { println(it) }
}

@Suppress("collections")
fun bySet(xs: List<String>) {
    xs.map { println(it) }
}

@Suppress("collections:DiscardedEagerMap")
fun bySetAndId(xs: List<String>) {
    xs.map { println(it) }
}

@Suppress("all")
fun byAll(xs: List<String>) {
    xs.map { println(it) }
}

// Not names of this rule: reported.
@Suppress("detekt:DiscardedEagerMap", "algorithms", "discardedeagermap")
fun notSuppressed(xs: List<String>) {
    xs.forEach { println(it) }
}
