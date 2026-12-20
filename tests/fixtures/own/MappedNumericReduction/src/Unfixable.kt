package fixtures.mappednumericreduction.unfixable

data class Item(val price: Int)

// Reported, no edit: a comment would be lost.
fun commented(items: List<Item>): Int = items.map { it.price } // per item
    .sum()

// Reported, no edit: a comment between map and sum.
fun doubled(items: List<Item>): Int =
    items
        .map { it.price * 2 } // EXPECT
        .sum()

// Reported, no edit: `.` then `?.` (the fixed expression would change type).
fun mixed(items: List<Item>): Int? = items.map { it.price }?.sum()

// Reported, no edit: an implicit receiver.
fun List<Item>.implicit(): Int = map { it.price }.sum()

// Reported, no edit: a Map's `sum` needs `entries.sumOf`.
fun mapSum(prices: Map<String, Int>): Int = prices.map { it.value }.sum()
