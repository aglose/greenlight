package own.suppressed

@Suppress("RegexInLoop")
fun byId(lines: List<String>) = lines.filter { Regex("a").matches(it) }

@Suppress("greenlight:RegexInLoop")
fun byPrefixedId(lines: List<String>) = lines.filter { Regex("b").matches(it) }

@Suppress("algorithms")
fun bySet(lines: List<String>) = lines.filter { Regex("c").matches(it) }

@Suppress("MappedNullFiltering")
fun notSuppressed(lines: List<String>) = lines.filter { Regex("d").matches(it) }
