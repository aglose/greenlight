package fixtures.distinctcountwithoutlist.positive

data class Span(val family: String, val start: Int)

fun mixed(spans: List<Span>): Boolean = spans.map { it.family }.toSet().size > 1 // EXPECT

fun unique(xs: List<String>): Int = xs.toSet().size // EXPECT

fun uniqueArray(xs: Array<String>): Int = xs.toSet().count() // EXPECT

fun uniqueInts(xs: IntArray): Int = xs.toSet().size // EXPECT

fun uniqueIterable(xs: Iterable<Long>): Int = xs.toSet().size // EXPECT

fun uniqueOrNull(xs: List<String>?): Int? = xs?.toSet()?.size // EXPECT

fun countList(xs: List<String>): Int = xs.toSet().count() // EXPECT

fun multiline(xs: List<Float>): Boolean =
    xs
        .toSet() // EXPECT
        .size > 100
