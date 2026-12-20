package own.negative

private val HOISTED = Regex("^#")

fun hoisted(lines: List<String>) = lines.count { HOISTED.containsMatchIn(it) }

fun once(line: String) = Regex("^#").containsMatchIn(line)

// The pattern changes per element, or is not a literal.
fun template(lines: List<String>, p: String) = lines.filter { Regex("^$p").containsMatchIn(it) }

fun variable(lines: List<String>, p: String) = lines.filter { Regex(p).containsMatchIn(it) }

fun withOption(lines: List<String>) = lines.filter { Regex("a", RegexOption.IGNORE_CASE).containsMatchIn(it) }

fun toRegexOfAVariable(lines: List<String>, p: String) = lines.filter { p.toRegex().containsMatchIn(it) }

// A for's range runs once.
fun range(xs: List<String>) {
    for (r in listOf(Regex("x"))) println(r)
}

// In place, not in a loop.
fun inPlace(line: String) = line.let { Regex("y").find(it) }

// A lambda kept for later, or passed to a function that is not the standard library's.
fun kept(): (String) -> Boolean = { Regex("z").matches(it) }

fun <T> twice(f: () -> T): T { f(); return f() }

fun notKnown() = twice { Regex("w") }

// A local function: may run any number of times.
fun local(lines: List<String>) {
    for (line in lines) {
        fun check() = Regex("v").matches(line)
        check()
    }
}

// The project's own Regex.
class Regex(val pattern: String)

fun own(lines: List<String>) = lines.map { Regex("u") }

// From the specification's must-not-fire list.

// A local val pattern, not a constant.
fun localPattern(lines: List<String>) {
    val p = "x+"
    for (l in lines) println(Regex(p).matches(l))
}

// The range of a for runs once.
fun findAllRange(text: String) {
    for (m in Regex("\\w+").findAll(text)) println(m.value)
}

// A lambda handed to a call that keeps it (not run per element).
fun stored(lines: List<String>): List<() -> Boolean> {
    val checks = mutableListOf<() -> Boolean>()
    for (l in lines) checks.add { Regex("a+").matches(l) }
    return checks
}

// lazy: built once per delegate.
fun lazyRegex(lines: List<String>) {
    for (l in lines) {
        val r by lazy { Regex("a+") }
        if (l.isEmpty()) println(r)
    }
}

// An object expression's method.
fun objects(lines: List<String>): List<Runnable> = lines.map {
    object : Runnable {
        override fun run() { println(Regex("a").matches(it)) }
    }
}

// Plain string operations, no regex.
fun splitAndReplace(lines: List<String>) = lines.map { it.split(",") + it.replace("a", "b") }

// Regex.escape builds a String, not a Regex.
fun escaped(lines: List<String>) = lines.map { Regex.escape(it) }

// Out of scope for v1: Regex.fromLiteral, java.util.regex.Pattern.compile, toPattern.
fun others(lines: List<String>) = lines.map { Regex.fromLiteral(".").matches(it) || java.util.regex.Pattern.compile("x").matcher(it).matches() || "y".toPattern().matcher(it).matches() }

// Not lexically in a loop: an extension called from loops elsewhere.
fun String.normalized() = replace("[^\\p{ASCII}]".toRegex(), "")

fun normalizeAll(lines: List<String>) = lines.map { it.normalized() }

// runCatching is not known to run its lambda in place.
fun caught(lines: List<String>) {
    for (l in lines) runCatching { Regex("b+").matches(l) }
}

// The function always ends right after: at most once per call.
fun firstWords(lines: List<String>): List<String> {
    for (l in lines) {
        if (l.startsWith("#")) {
            val words = l.split("\\s+".toRegex())
            return words
        }
    }
    return emptyList()
}

fun throwsAfter(lines: List<String>) {
    var i = 0
    while (i < lines.size) {
        if (Regex("!+").matches(lines[i])) {
            println(lines[i])
            throw IllegalStateException("bang")
        }
        i++
    }
}

// lint's DrawAllocation domain.
class Canvas
open class View {
    open fun onDraw(canvas: Canvas) {}
}
class Chart(private val labels: List<String>) : View() {
    override fun onDraw(canvas: Canvas) {
        for (l in labels) println(Regex("\\d+").find(l))
    }
}

// Not used where it is built: each iteration's object may be wanted (stored, collected,
// returned, or the lambda's result).
fun stored(lines: List<String>) = lines.map { Regex("abc") }.toSet().size

fun collected(lines: List<String>): List<Regex> {
    val out = mutableListOf<Regex>()
    for (l in lines) {
        out.add(Regex("x"))
    }
    return out
}

fun repeated() = repeat(3) { Regex("d") }

// An unconditional `break` after it: the loop runs it at most once.
fun broken(lines: List<String>) {
    for (l in lines) {
        println(Regex("a").matches(l))
        break
    }
}

// An argument of a function outside `kotlin.text`.
fun consume(r: Regex) = r.pattern

fun passed(lines: List<String>) = lines.forEach { consume(Regex("y")) }
