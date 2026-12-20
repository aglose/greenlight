package fixtures.repeatedlistappend.suppressed

@Suppress("RepeatedListAppend")
fun byId(words: List<String>): String {
    var s = ""
    for (w in words) s += w
    return s
}

@Suppress("greenlight:RepeatedListAppend")
fun byPrefixedId(words: List<String>): String {
    var s = ""
    for (w in words) s += w
    return s
}

@Suppress("algorithms")
fun bySet(words: List<String>): String {
    var s = ""
    for (w in words) s += w
    return s
}

@Suppress("MappedNullFiltering")
fun notSuppressed(words: List<String>): String {
    var s = ""
    for (w in words) s += w
    return s
}
