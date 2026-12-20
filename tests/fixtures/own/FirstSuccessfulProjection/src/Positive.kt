package fixtures.firstsuccessfulprojection

fun firstId(raw: List<String>): Int? = raw.mapNotNull { it.toIntOrNull() }.firstOrNull()

fun nullable(raw: List<String>?): Int? = raw?.mapNotNull { it.toIntOrNull() }?.firstOrNull()
