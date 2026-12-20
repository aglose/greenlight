package fixtures.mappedtoset

@Suppress("MappedToSet")
fun suppressed(users: List<Pair<Int, String>>): Set<String> = users.map { it.second }.toSet()
