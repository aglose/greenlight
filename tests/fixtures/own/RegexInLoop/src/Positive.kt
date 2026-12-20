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

fun repeated() = repeat(3) { Regex("d") }

fun inPlaceInsideALoop(lines: List<String>) {
    for (line in lines) {
        line.let { Regex("e").find(it) }
    }
}

fun anonymous(lines: List<String>) = lines.map(fun(line: String) = Regex("f").matches(line))

fun qualified(lines: List<String>) = lines.forEach { kotlin.text.Regex("g").find(it) }
