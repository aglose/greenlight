package fixtures.distinctcountwithoutlist.positive

data class Span(val family: String, val start: Int)

fun mixed(spans: List<Span>): Boolean = spans.map { it.family }.distinct().size > 1 // EXPECT

fun unique(xs: List<String>): Int = xs.distinct().size // EXPECT

fun uniqueArray(xs: Array<String>): Int = xs.distinct().count() // EXPECT

fun uniqueInts(xs: IntArray): Int = xs.distinct().size // EXPECT

fun uniqueIterable(xs: Iterable<Long>): Int = xs.distinct().size // EXPECT

fun uniqueOrNull(xs: List<String>?): Int? = xs?.distinct()?.size // EXPECT

fun countList(xs: List<String>): Int = xs.distinct().count() // EXPECT

fun multiline(xs: List<Float>): Boolean =
    xs
        .distinct() // EXPECT
        .size > 100
