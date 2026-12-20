package fixtures.repeatedlistappend.negative

import kotlin.properties.Delegates

// A MutableList val: += is add().
fun mutable(items: List<Int>): List<Int> {
    val out = mutableListOf<Int>()
    for (i in items) out += i
    return out
}

// A literal, tiny bound: never more than three copies.
fun tiny(): List<Int> {
    var out = emptyList<Int>()
    for (i in 0 until 3) out += i
    return out
}

// A delegated local: every assignment must be a new instance (observers, snapshot state).
fun delegated(items: List<Int>, onChange: (List<Int>) -> Unit) {
    var observed: List<Int> by Delegates.observable(emptyList()) { _, _, new -> onChange(new) }
    for (i in items) observed = observed + i
}

// A property: other code may hold earlier snapshots.
class Holder {
    var items: List<Int> = emptyList()
    fun addAll(xs: List<Int>) {
        for (x in xs) items += x
    }
}

// The accumulator is read inside the loop: each intermediate list is observed.
fun snapshots(xs: List<Int>): List<List<Int>> {
    var acc = emptyList<Int>()
    val seen = mutableListOf<List<Int>>()
    for (x in xs) {
        acc = acc + x
        seen.add(acc)
    }
    return seen
}

// Captured by a lambda that outlives the loop.
fun captured(xs: List<Int>): () -> Int {
    var acc = emptyList<Int>()
    val size = { acc.size }
    for (x in xs) acc += x
    return size
}

// Not in a loop.
fun once(xs: List<Int>, x: Int): List<Int> {
    var acc = xs
    acc += x
    return acc
}

// Prepending: a different shape (and fix).
fun prepend(xs: List<Int>): List<Int> {
    var acc = emptyList<Int>()
    for (x in xs) acc = listOf(x) + acc
    return acc
}

// A CharArray appended to a String: String.plus(Any?) prints "[C@…", StringBuilder.append(CharArray) the chars.
fun chars(parts: List<CharArray>): String {
    var s = ""
    for (p in parts) s += p
    return s
}

// A nullable String accumulator: String?.plus.
fun nullable(words: List<String>): String? {
    var s: String? = null
    for (w in words) s += w
    return s
}

// A numeric accumulator.
fun total(xs: List<Int>): Int {
    var t = 0
    for (x in xs) t += x
    return t
}

// repeat with a literal count.
fun three(): String {
    var s = ""
    repeat(3) { s += "ab" }
    return s
}

// A small constant bound, and a short listOf.
const val FEW = 4

fun few(): String {
    var s = ""
    for (i in 1..FEW) s += "x"
    listOf("a", "b").forEach { s += it }
    return s
}

// Declared in the loop: a fresh variable each iteration.
fun inner(xs: List<List<Int>>): Int {
    var n = 0
    for (x in xs) {
        var acc = emptyList<Int>()
        acc += x
        n += acc.size
    }
    return n
}

// A set: out of scope for v1.
fun sets(xs: List<Int>): Set<Int> {
    var seen = emptySet<Int>()
    for (x in xs) seen += x
    return seen
}

// The appended element mentions the variable.
fun sizes(xs: List<Int>): List<Int> {
    var acc = emptyList<Int>()
    for (x in xs) acc = acc + acc.size
    return acc
}

// A lambda passed to a function that is not the standard library's inline one.
fun later(xs: List<Int>, run: (() -> Unit) -> Unit): List<Int> {
    var acc = emptyList<Int>()
    for (x in xs) acc += x
    run { acc.size }
    return acc
}

// Reset on every iteration: the list does not grow across them.
fun reset(xs: List<Int>): List<Int> {
    var out = emptyList<Int>()
    for (x in xs) {
        out = emptyList()
        out += x
    }
    return out
}
