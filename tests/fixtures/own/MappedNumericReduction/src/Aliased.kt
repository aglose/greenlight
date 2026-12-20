package fixtures.mappednumericreduction.aliased

import kotlin.collections.maxOf as sumOf

// Silent: `sumOf` is imported as another name for `maxOf` (review item 2), so `sumOf { … }` here
// would take the maximum.
fun total(xs: List<String>): Int = xs.map { it.length }.sum()
