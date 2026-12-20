package fixtures.reversedtraversalcopy.positive

enum class Zone { LOW, MID, HIGH }

fun zonesTopDown() {
    Zone.entries.reversed().forEach { println(it) } // EXPECT
}

fun loopFresh(xs: List<Int>) {
    for (x in xs.filter { it > 0 }.reversed()) println(x) // EXPECT
}

fun localFresh(xs: List<String>) {
    val names = xs.map { it.uppercase() }
    for (n in names.reversed()) println(n) // EXPECT
}

fun literalList() {
    listOf("a", "b", "c").reversed().forEachIndexed { i, s -> println("$i$s") } // EXPECT
}

fun entriesLoop() {
    for (z in Zone.entries.reversed()) println(z.name) // EXPECT
}

fun localEntries() {
    val zones = Zone.entries
    zones.reversed().forEach { println(it) } // EXPECT
}
