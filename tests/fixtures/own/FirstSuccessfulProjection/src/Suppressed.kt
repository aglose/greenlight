package fixtures.firstsuccessfulprojection

@Suppress("FirstSuccessfulProjection")
fun suppressed(raw: List<String>): Int? = raw.mapNotNull { it.toIntOrNull() }.firstOrNull()
