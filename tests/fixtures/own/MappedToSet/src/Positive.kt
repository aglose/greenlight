package fixtures.mappedtoset

fun uniqueNames(users: List<Pair<Int, String>>): Set<String> = users.map { it.second }.toSet()

fun nullable(users: List<Pair<Int, String>>?): Set<String>? = users?.map { it.second }?.toSet()
