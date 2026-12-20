package fixtures.mappednumericreduction.positive

data class Item(val name: String, val price: Int, val weight: Double, val stock: Long)

fun total(items: List<Item>): Int = items.map { it.price }.sum() // EXPECT

fun totalWeight(items: Collection<Item>): Double = items.map { it.weight }.sum() // EXPECT

fun heaviest(items: List<Item>): Double = items.map { it.weight }.max() // EXPECT

fun cheapestOrNull(items: Set<Item>): Int? = items.map { it.price }.minOrNull() // EXPECT

fun stockOf(items: Sequence<Item>): Long = items.map { it.stock }.sum() // EXPECT

fun longestName(items: Array<Item>): Int = items.map { it.name.length }.max() // EXPECT

fun lastName(items: List<Item>): String? = items.map { it.name }.maxOrNull() // EXPECT

fun priciest(prices: Map<String, Int>): Int = prices.map { it.value }.max() // EXPECT

fun safeCall(items: List<Item>?): Int? = items?.map { i: Item -> i.price }?.sum() // EXPECT

fun tripled(items: List<Item>): Int =
    items
        .map { it.price * 3 }
        .sum()
