// Conformance cases for the P-stdlib rows: StringBuilder and buildString
//
// Run ONCE with the real Kotlin runtime by tools/rulesrc/stdlib-conformance.sh; the output is
// text.out (committed beside this file, never hand-edited). `src/rulesrc/stdlib/conformance.rs`
// parses the `t("id") { expr }` lines below, evaluates each expression through the builtin table
// with a fake Host, renders the value as `show` does, and compares it with the .out line.
// A `u(...)` case is not run here: the rows must REFUSE it (a stop), because the JVM's answer
// depends on static types a run-time value does not carry.

import kotlin.math.abs

fun esc(s: String): String {
    val sb = StringBuilder()
    for (c in s) {
        when {
            c == '\\' -> sb.append("\\\\")
            c == '"' -> sb.append("\\\"")
            c == '\n' -> sb.append("\\n")
            c == '\r' -> sb.append("\\r")
            c == '\t' -> sb.append("\\t")
            c.code in 0x20..0x7e -> sb.append(c)
            else -> sb.append("\\u" + c.code.toString(16).uppercase().padStart(4, '0'))
        }
    }
    return sb.toString()
}

fun show(v: Any?): String = when (v) {
    null -> "null"
    is String -> "\"" + esc(v) + "\""
    is Char -> "'" + esc(v.toString()) + "'"
    is Long -> v.toString() + "L"
    is Int, is Boolean, is Double -> v.toString()
    is Unit -> "Unit"
    is Map<*, *> -> "map{" + v.entries.joinToString(", ") { show(it.key) + "=" + show(it.value) } + "}"
    is Set<*> -> "set[" + v.joinToString(", ") { show(it) } + "]"
    is Iterable<*> -> "[" + v.joinToString(", ") { show(it) } + "]"
    is Pair<*, *> -> "(" + show(v.first) + ", " + show(v.second) + ")"
    is Triple<*, *, *> -> "(" + show(v.first) + ", " + show(v.second) + ", " + show(v.third) + ")"
    is Map.Entry<*, *> -> "entry(" + show(v.key) + ", " + show(v.value) + ")"
    is IndexedValue<*> -> "iv(" + v.index + ", " + show(v.value) + ")"
    is MatchResult -> "match(" + show(v.value) + ", " + v.range.first + ".." + v.range.last + ")"
    is Regex -> "regex(" + show(v.pattern) + ")"
    is Sequence<*> -> "SEQUENCE!"
    else -> v.toString()
}

fun t(id: String, f: () -> Any?) {
    try {
        println("$id: " + show(f()))
    } catch (e: Throwable) {
        println("$id: !" + e.javaClass.simpleName)
    }
}

@Suppress("UNUSED_PARAMETER")
fun u(id: String, f: () -> Any?) {}

fun main() {
    t("append.string") { StringBuilder().append("ab").toString() }
    t("append.chain") { StringBuilder().append("a").append(1).append('c').append(true).append(2L).toString() }
    t("append.char") { StringBuilder().append('x').append('y').toString() }
    t("append.list") { StringBuilder().append(listOf(1, 2)).toString() }
    t("append.double") { StringBuilder().append(2.5).toString() }
    t("append.surrogate") { StringBuilder().append("\uD83D").append("\uDE00").toString() }
    t("append.mutates.in.place") { run { val sb = StringBuilder(); sb.append("a"); sb.append("b"); sb.toString() } }
    t("appendLine.1") { StringBuilder().appendLine("a").appendLine("b").toString() }
    t("appendLine.empty") { StringBuilder().append("a").appendLine().append("b").toString() }
    t("appendLine.int") { StringBuilder().appendLine(5).toString() }
    t("ctor.string") { StringBuilder("ab").append("c").toString() }
    t("ctor.capacity") { StringBuilder(16).append("c").toString() }
    t("length.1") { StringBuilder("abc").length }
    t("length.empty") { StringBuilder().length }
    t("insert.1") { StringBuilder("ab").insert(1, "X").toString() }
    t("insert.start") { StringBuilder("ab").insert(0, 5).toString() }
    t("insert.end") { StringBuilder("ab").insert(2, 'c').toString() }
    t("insert.oob") { StringBuilder("ab").insert(5, "X") }
    t("setLength.shrink") { run { val sb = StringBuilder("abcd"); sb.setLength(2); sb.toString() } }
    t("setLength.grow") { run { val sb = StringBuilder("ab"); sb.setLength(3); sb.toString().length } }
    t("setLength.neg") { StringBuilder("ab").setLength(-1) }
    t("clear.1") { run { val sb = StringBuilder("abc"); sb.clear(); sb.toString() } }
    t("setCharAt.unit") { StringBuilder("ab").setCharAt(0, 'x') }
    t("setCharAt.mutates") { run { val sb = StringBuilder("abc"); sb.setCharAt(1, ' '); sb.toString() } }
    t("setCharAt.utf16") { run { val sb = StringBuilder("\uD83D\uDE00!"); sb.setCharAt(1, 'x'); sb.toString() } }
    t("setCharAt.negative") { StringBuilder("ab").setCharAt(-1, 'x') }
    t("setCharAt.end") { StringBuilder("ab").setCharAt(2, 'x') }
    t("deleteCharAt.1") { StringBuilder("abc").deleteCharAt(1).toString() }
    t("deleteCharAt.oob") { StringBuilder("abc").deleteCharAt(3) }
    t("isEmpty.1") { StringBuilder().isEmpty() }
    t("isNotEmpty.1") { StringBuilder("a").isNotEmpty() }
    t("indexOf.1") { StringBuilder("abcb").indexOf("b") }
    t("contains.1") { StringBuilder("abc").contains("bc") }
    t("buildString.1") { buildString { append("a"); append(1); appendLine("x"); appendLine() } }
    t("buildString.empty") { buildString { } }
    t("buildString.length") { buildString { append("abc"); append(length) } }
    t("buildString.loop") { buildString { (1..3).forEach { append(it) } } }
    t("buildString.char") { buildString { append('a'); append('b') } }
}
