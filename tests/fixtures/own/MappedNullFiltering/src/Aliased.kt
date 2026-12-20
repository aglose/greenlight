package own.aliased

import kotlin.collections.filter as mapNotNull

// Silent: `mapNotNull` here is another name for `filter` (review items 2, 3).
fun f(xs: List<String>) = xs.map { it.toIntOrNull() }.filterNotNull()
