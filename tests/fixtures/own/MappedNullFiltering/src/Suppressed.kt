package own.suppressed

@Suppress("MappedNullFiltering")
fun byId(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() }.filterNotNull()

@Suppress("greenlight:MappedNullFiltering")
fun byPrefixedId(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() }.filterNotNull()

@Suppress("algorithms")
fun bySet(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() }.filterNotNull()

@Suppress("algorithms:MappedNullFiltering")
fun bySetAndId(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() }.filterNotNull()

@Suppress("all")
fun byAll(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() }.filterNotNull()

// Not names of this rule: reported.
@Suppress("detekt:MappedNullFiltering", "RegexInLoop", "mappednullfiltering")
fun notSuppressed(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() }.filterNotNull()
