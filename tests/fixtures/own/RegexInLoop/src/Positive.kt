package own

fun forLoop(lines: List<String>): Int {
    var n = 0
    for (line in lines) {
        if (Regex("^#").containsMatchIn(line)) n++
    }
    return n
}

fun whileLoop(lines: List<String>): Int {
    var i = 0
    while (i < lines.size && !Regex("""\d+""").matches(lines[i])) {
        i++
    }
    return i
}

fun whileCondition(lines: List<String>): Int {
    var i = 0
    while (Regex("a+").matches(lines[i])) i++
    return i
}

fun doWhile(lines: Iterator<String>): Int {
    var n = 0
    do {
        val line = lines.next()
        if ("x+".toRegex().matches(line)) n++
    } while (lines.hasNext())
    return n
}

fun forEachLambda(lines: List<String>) = lines.forEach { println(Regex("b").find(it)) }

fun filterLambda(lines: List<String>) = lines.filter { "c".toRegex().containsMatchIn(it) }

fun inPlaceInsideALoop(lines: List<String>) {
    for (line in lines) {
        line.let { Regex("e").find(it) }
    }
}

fun anonymous(lines: List<String>) = lines.map(fun(line: String) = Regex("f").matches(line))

fun qualified(lines: List<String>) = lines.forEach { kotlin.text.Regex("g").find(it) }

// A continue before the return: the loop goes on.
fun continued(lines: List<String>): List<String> {
    for (l in lines) {
        if (l.startsWith("#")) {
            val words = l.split("\\s+".toRegex())
            if (words.size < 2) continue
            return words
        }
    }
    return emptyList()
}

// A try in the loop: an exception after the call goes on with the loop.
fun caughtInLoop(lines: List<String>): Int {
    for (l in lines) {
        try {
            val n = Regex("\\d+").find(l)!!.value.toInt()
            return n
        } catch (e: NullPointerException) {
            println(e)
        }
    }
    return 0
}

// An argument of a `kotlin.text` function.
fun splitArgument(lines: List<String>) = lines.map { it.split(Regex("\\s+")) }

// `break` of a loop that is itself in a loop: once per run of the inner loop.
fun breakInNestedLoop(rows: List<List<String>>) {
    for (row in rows) {
        for (cell in row) {
            println(Regex("h").matches(cell))
            break
        }
    }
}
