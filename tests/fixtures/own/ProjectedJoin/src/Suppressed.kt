package fixtures.projectedjoin.suppressed

@Suppress("ProjectedJoin")
fun byId(xs: List<String>): String = xs.map { it.trim() }.joinToString()

@Suppress("greenlight:ProjectedJoin")
fun byPrefixedId(xs: List<String>): String = xs.map { it.trim() }.joinToString()

@Suppress("algorithms")
fun bySet(xs: List<String>): String = xs.map { it.trim() }.joinToString()

@Suppress("MappedNullFiltering")
fun notSuppressed(xs: List<String>): String = xs.map { it.trim() }.joinToString()
