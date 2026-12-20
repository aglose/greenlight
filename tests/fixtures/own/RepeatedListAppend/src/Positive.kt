package fixtures.repeatedlistappend.positive

fun trimmed(items: List<String>): List<String> {
    var out: List<String> = emptyList()
    for (s in items) {
        out = out + s.trim() // EXPECT
    }
    return out
}

fun doubled(items: List<Int>): List<Int> {
    var out = listOf<Int>()
    for (i in items) out += i * 2 // EXPECT
    return out
}

fun flattened(pages: List<List<String>>): List<String> {
    var all = emptyList<String>()
    pages.forEach { all = all + it } // EXPECT
    return all
}

fun drain(src: Iterator<String>): List<String> {
    var acc = emptyList<String>()
    while (src.hasNext()) acc += src.next() // EXPECT
    return acc
}

fun joined(words: List<String>): String {
    var s = ""
    for (w in words) s += w // EXPECT
    return s
}

fun csv(words: Array<String>): String {
    var s = ""
    for (w in words) {
        s = s + w + "," // EXPECT
    }
    return s
}

const val PAGES = 20

fun paged(fetch: (Int) -> List<Int>): List<Int> {
    var all = emptyList<Int>()
    for (page in 0 until PAGES) all += fetch(page) // EXPECT
    return all
}
