package fixtures.mappednumericreduction.suppressed

@Suppress("MappedNumericReduction")
fun byId(xs: List<String>): Int = xs.map { it.length }.sum()

@Suppress("greenlight:MappedNumericReduction")
fun byPrefixedId(xs: List<String>): Int = xs.map { it.length }.sum()

@Suppress("algorithms")
fun bySet(xs: List<String>): Int = xs.map { it.length }.sum()

@Suppress("MappedNullFiltering")
fun notSuppressed(xs: List<String>): Int = xs.map { it.length }.sum()
