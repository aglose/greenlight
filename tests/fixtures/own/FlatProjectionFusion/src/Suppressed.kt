package fixtures.flatprojectionfusion

@Suppress("FlatProjectionFusion")
fun suppressed(groups: List<List<String>>): List<String> = groups.map { it.map(String::trim) }.flatten()
