package fixtures.mappednumericreduction.shadowed

data class Item(val price: Int)

// Silent: the name the message gives would not mean the standard library's function here.

// The file declares its own `sumOf` for lists of items: the rename would call it.
fun List<Item>.sumOf(selector: (Item) -> Int): Int = -selector(first())

fun total(items: List<Item>): Int = items.map { it.price }.sum()

// A class with a member `maxOf`.
class Prices(private val all: List<Int>) : Iterable<Int> by all {
    fun maxOf(selector: (Int) -> Int): Int = 0
}

fun top(prices: Prices): Int = prices.map { it * 2 }.max()

// A local extension `sumOf` (review item 26): writing `sumOf { … }` would call it.
fun local(xs: List<String>): Int {
    fun List<String>.sumOf(block: (String) -> Int) = 99
    return xs.map { it.length }.sum()
}
