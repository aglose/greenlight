package fixtures.flatprojectionfusion

fun trimAll(groups: List<List<String>>): List<String> = groups.flatMap { it.map(String::trim) }

fun nullable(groups: List<List<Int>>?): List<Int>? = groups?.flatMap { listOf(it.size) }
