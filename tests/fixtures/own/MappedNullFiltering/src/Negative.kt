package own.negative

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.map

// A Flow's map and filterNotNull are not the standard library's.
fun flows(xs: Flow<String>): Flow<Int> = xs.map { it.toIntOrNull() }.filterNotNull()

// `?.` then `.`: mapNotNull would change the expression's type.
fun mixed(xs: List<String>?): List<Int> = xs?.map { it.toIntOrNull() }.orEmpty().filterNotNull()

// A primitive array's map has no mapNotNull of the same receiver.
fun primitive(xs: IntArray): List<Int> = xs.map { if (it > 0) it else null }.filterNotNull()

// Text: not a collection's map.
fun text(s: String): List<Int> = s.map { it.digitToIntOrNull() }.filterNotNull()

// Not one chain.
fun separate(xs: List<String>): List<Int> {
    val ys = xs.map { it.toIntOrNull() }
    return ys.filterNotNull()
}

fun other(xs: List<String?>): List<String> = xs.filterNotNull()

fun indexed(xs: List<String>): List<Int> = xs.mapIndexed { i, s -> s.toIntOrNull()?.plus(i) }.filterNotNull()

// A class of the project's with functions of the same names.
class Box<T>(val items: List<T>) {
    fun <R> map(f: (T) -> R): Box<R> = Box(items.map(f))

    fun filterNotNull(): List<T> = items.filter { it != null }
}

fun user(b: Box<String>): List<Int?> = b.map { it.toIntOrNull() }.filterNotNull()

// Not resolved: silent.
fun unknown(xs: NoSuchType) = xs.map { it }.filterNotNull()

// An implicit receiver: what `mapNotNull` would mean there is not known.
fun implicitReceiver(xs: List<String>): List<Int> = with(xs) { map { it.toIntOrNull() }.filterNotNull() }
