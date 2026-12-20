package fixtures.sortedendpointselection.suppressed

@Suppress("SortedEndpointSelection")
fun byId(xs: List<Int>): Int? = xs.sorted().firstOrNull()

@Suppress("greenlight:SortedEndpointSelection")
fun byPrefixedId(xs: List<Int>): Int? = xs.sorted().firstOrNull()

@Suppress("algorithms")
fun bySet(xs: List<Int>): Int? = xs.sorted().firstOrNull()

@Suppress("MappedNullFiltering")
fun notSuppressed(xs: List<Int>): Int? = xs.sorted().firstOrNull()
