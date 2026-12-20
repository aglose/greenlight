package fixtures.mappednumericreduction.shadowed

data class Item(val price: Int)

// The file declares its own `sumOf` for lists of items: the rename would call it.
fun List<Item>.sumOf(selector: (Item) -> Int): Int = -selector(first())

fun total(items: List<Item>): Int = items.map { it.price }.sum()

// A class with a member `maxOf`.
class Prices(private val all: List<Int>) : Iterable<Int> by all {
    fun maxOf(selector: (Int) -> Int): Int = 0
}

fun top(prices: Prices): Int = prices.map { it * 2 }.max()
