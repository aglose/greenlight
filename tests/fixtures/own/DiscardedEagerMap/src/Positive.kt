package fixtures.discardedeagermap.positive

fun logAll(xs: List<String>) {
    xs.map { println(it) } // EXPECT
    println("done")
}

fun lastStatement(xs: List<String>) {
    xs.map { println(it) } // EXPECT
}

fun indexed(xs: Array<String>) {
    xs.mapIndexed { i, s -> println("$i $s") } // EXPECT
}

fun notNull(xs: Set<String?>) {
    xs.mapNotNull { it?.let(::println) } // EXPECT
}

fun inUnitLambda(groups: List<List<String>>) {
    groups.forEach { g -> g.map { println(it) } } // EXPECT
}

fun branch(xs: List<String>, verbose: Boolean) {
    if (verbose) xs.map { println(it) } else println(xs.size) // EXPECT
}

fun entries(m: Map<String, Int>) {
    m.map { (k, v) -> println("$k=$v") } // EXPECT
}

fun inApply(sb: StringBuilder, xs: List<String>): StringBuilder = sb.apply {
    xs.map { append(it) } // EXPECT
}

fun sink(out: MutableList<Int>, xs: IntArray) {
    xs.map { out.add(it * 2) } // EXPECT
}

fun chars(s: String) {
    s.mapIndexed { i, c -> println("$i$c") } // EXPECT
}

fun safeCall(xs: List<String>?) {
    xs?.map { println(it) } // EXPECT
}

fun inWhen(xs: List<String>, k: Int) {
    when (k) {
        0 -> xs.map { println(it) } // EXPECT
        else -> println(k)
    }
}

fun inLoop(groups: List<List<String>>) {
    for (g in groups) {
        g.map { println(it) } // EXPECT
    }
}
