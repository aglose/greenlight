package fixtures.mappedtoset

// Sequence is lazy.
fun lazy(users: Sequence<Pair<Int, String>>): Set<String> = users.map { it.second }.toSet()

// Already mapTo.
fun already(users: List<Pair<Int, String>>): Set<String> = users.mapTo(LinkedHashSet()) { it.second }

// Identity map is RedundantHigherOrderMapUsage.
fun identity(xs: List<String>): Set<String> = xs.map { it }.toSet()
