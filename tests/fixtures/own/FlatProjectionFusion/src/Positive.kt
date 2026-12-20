package fixtures.flatprojectionfusion

fun trimAll(groups: List<List<String>>): List<String> = groups.map { it.map(String::trim) }.flatten()

fun nullable(groups: List<List<Int>>?): List<Int>? = groups?.map { listOf(it.size) }?.flatten()
