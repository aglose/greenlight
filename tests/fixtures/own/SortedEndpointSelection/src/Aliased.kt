package fixtures.sortedendpointselection.aliased

import kotlin.collections.maxOrNull as minOrNull

// Silent: `minOrNull` names the standard library's `maxOrNull` here.
fun smallest(xs: List<Int>): Int? = xs.sorted().firstOrNull()
