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
