package split.custom

fun String.split(c: Char) = listOf(c.toString())
fun List<String>.last() = "custom"
fun differentSplit(s: String) = s.split(':').first()
fun differentEnd(s: String) = s.split("/").last()
