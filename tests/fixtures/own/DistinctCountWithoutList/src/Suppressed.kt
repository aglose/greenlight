package fixtures.distinctcountwithoutlist.suppressed

@Suppress("DistinctCountWithoutList")
fun byId(xs: List<String>): Int = xs.distinct().size

@Suppress("greenlight:DistinctCountWithoutList")
fun byPrefixedId(xs: List<String>): Int = xs.distinct().size

@Suppress("collections")
fun bySet(xs: List<String>): Int = xs.distinct().size

@Suppress("collections:DistinctCountWithoutList")
fun bySetAndId(xs: List<String>): Int = xs.distinct().size

@Suppress("all")
fun byAll(xs: List<String>): Int = xs.distinct().size

// Not names of this rule: reported.
@Suppress("detekt:DistinctCountWithoutList", "algorithms", "distinctcountwithoutlist")
fun notSuppressed(xs: List<String>): Int = xs.distinct().size
