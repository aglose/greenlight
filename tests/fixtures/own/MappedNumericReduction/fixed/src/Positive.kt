package fixtures.mappednumericreduction.positive

data class Item(val name: String, val price: Int, val weight: Double, val stock: Long)

fun total(items: List<Item>): Int = items.sumOf { it.price } // EXPECT

fun totalWeight(items: Collection<Item>): Double = items.sumOf { it.weight } // EXPECT

fun heaviest(items: List<Item>): Double = items.maxOf { it.weight } // EXPECT

fun cheapestOrNull(items: Set<Item>): Int? = items.minOfOrNull { it.price } // EXPECT

fun stockOf(items: Sequence<Item>): Long = items.sumOf { it.stock } // EXPECT

fun longestName(items: Array<Item>): Int = items.maxOf { it.name.length } // EXPECT

fun lastName(items: List<Item>): String? = items.maxOfOrNull { it.name } // EXPECT

fun priciest(prices: Map<String, Int>): Int = prices.maxOf { it.value } // EXPECT

fun safeCall(items: List<Item>?): Int? = items?.sumOf { i: Item -> i.price } // EXPECT

fun tripled(items: List<Item>): Int =
    items
        .sumOf { it.price * 3 }
