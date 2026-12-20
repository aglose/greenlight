package fixtures.duplicatemapprobe

fun price(prices: Map<String, Int>, sku: String): Int =
    if (prices.containsKey(sku)) prices.getValue(sku) else 0

fun label(names: Map<Int, String>, id: Int): String? =
    if (id in names) names[id] else null

fun isLong(names: Map<Int, String>, id: Int): Boolean =
    names.containsKey(id) && names.getValue(id).length > 10

fun absentOrShort(names: Map<Int, String>, id: Int): Boolean =
    !names.containsKey(id) || names.getValue(id).length < 3
