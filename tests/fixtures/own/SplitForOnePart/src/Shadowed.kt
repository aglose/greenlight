package split.shadow

fun String.substringBefore(c: Char) = c.toString()
fun String.substringAfterLast(s: String) = s
fun prefix(s: String) = s.split(':').first()
fun suffix(s: String) = s.split("/").last()
