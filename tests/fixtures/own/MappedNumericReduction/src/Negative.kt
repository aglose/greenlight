package fixtures.mappednumericreduction.negative

import java.math.BigDecimal

data class Item(val name: String, val price: Int, val weight: Double, val discount: Int?, val big: BigDecimal)

// No sumOf overload for Float: `sumOf { it.weight.toFloat() }` is an overload ambiguity error.
fun floats(items: List<Item>): Float = items.map { it.weight.toFloat() }.sum()

// No sumOf overload for Short (Iterable<Short>.sum() returns Int).
fun shorts(items: List<Item>): Int = items.map { it.price.toShort() }.sum()

// An integer literal as the lambda's result: K1 warns "chosen only by @OverloadResolutionByLambdaReturnType".
fun literal(items: List<Item>): Int = items.map { 1 }.sum()

// Literal results in every branch: same overload-resolution warning.
fun flags(items: List<Item>): Int = items.map { if (it.price > 0) 1 else 0 }.sum()

// A literal result in one branch of a when, or returned by label.
fun whenLiteral(items: List<Item>): Int = items.map { when { it.price > 0 -> it.price; else -> -1 } }.sum()

fun labelled(items: List<Item>): Int = items.map l@{ if (it.price < 0) return@l 0; it.price }.sum()

// There is no averageOf.
fun mean(items: List<Item>): Double = items.map { it.weight }.average()

// The mapped list is used twice: removing it would compute the projection twice.
fun range(items: List<Item>): Int {
    val prices = items.map { it.price }
    return prices.max() - prices.min()
}

// mapNotNull, not map.
fun discounts(items: List<Item>): Int = items.mapNotNull { it.discount }.sum()

// The projection needs the index: there is no indexed sumOf.
fun weighted(items: List<Item>): Int = items.mapIndexed { i, it -> it.price * i }.sum()

// A user-defined `map`, not kotlin.collections.map.
class Box<T>(val value: T) {
    fun <R> map(f: (T) -> R): Box<R> = Box(f(value))
}
fun Box<Int>.sum(): Int = value
fun boxed(): Int = Box(2).map { it + 1 }.sum()

// The terminal is not adjacent to map.
fun sortedFirst(items: List<Item>): Int = items.map { it.price }.sorted().sum()

// Sum of a mapped list stored in a property is not a chain.
val cached: List<Int> = listOf(1, 2, 3).map { it * 2 }
fun later(): Int = cached.sum()

// Explicit type arguments on map: the element type is chosen by hand.
fun explicit(items: List<Item>): Long = items.map<Item, Long> { it.price.toLong() }.sum()

// An element type outside the list (BigDecimal), and a nullable one.
fun bigs(items: List<Item>): BigDecimal? = items.map { it.big }.maxOrNull()

fun nullables(items: List<Item>): Int? = items.map { it.discount }.firstOrNull()

// An identity map is RedundantHigherOrderMapUsage's.
fun identity(prices: List<Int>): Int = prices.map { it }.sum()

fun identityNamed(prices: List<Int>): Int = prices.map { p -> p }.max()

// An anonymous function is neither a lambda literal nor a reference.
fun anonymous(items: List<Item>): Int = items.map(fun(i: Item) = i.price).sum()

// `return@map`: the resolver does not type the lambda's result, so the element type is not known
// (were it, the finding would come without an edit: the rename would change the label).
fun returnAtMap(items: List<Item>): Int = items.map { if (it.price < 0) return@map it.price * 2; it.price }.sum()

// A callable reference: the resolver does not type `String::length` as an argument of `map`.
fun byReference(names: List<String>): Int = names.map(String::length).sum()

// A safe call: the resolver does not type `it` in `items?.map { … }`.
fun safeCall(items: List<Item>?): Int? = items?.map { it.price }?.sum()

// An implicit receiver: what `sumOf` would mean there is not known.
fun List<Item>.implicit(): Int = map { it.price }.sum()
