package fixtures.duplicatemapprobe

@Suppress("DuplicateMapProbe")
fun suppressed(prices: Map<String, Int>, sku: String): Int =
    if (prices.containsKey(sku)) prices.getValue(sku) else 0
