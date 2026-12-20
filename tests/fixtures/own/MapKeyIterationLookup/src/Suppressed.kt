package fixtures.mapkeyiterationlookup

@Suppress("MapKeyIterationLookup")
fun suppressed(stock: Map<String, Int>): Int {
    var n = 0
    for (k in stock.keys) n += stock[k] ?: 0
    return n
}
