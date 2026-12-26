package split

// For "aaa", the final part here is "a", whereas substringAfterLast("aa") gives "".
fun overlapping(s: String) = s.split("aa").last()
fun empty(s: String) = s.split("").first()
fun computed(s: String, c: Char) = s.split(c).last()
fun template(s: String, c: Char) = s.split("$c").last()
fun several(s: String) = s.split(':', '/').last()
fun spread(s: String) = s.split(*charArrayOf(':')).first()
fun regex(s: String) = s.split(Regex("a")).first()
fun limited(s: String) = s.split(':', limit = 1).first()
fun folded(s: String) = s.split("a", ignoreCase = true).last()
fun mutable(s: StringBuilder) = s.split(':').first()
fun general(s: CharSequence) = s.split(':').last()
fun safe(s: String?) = s?.split(':')?.first()
fun predicate(s: String) = s.split(':').last { it.isNotEmpty() }
fun nullable(s: String) = s.split(':').firstOrNull()
fun explicit(s: String) = s.split(':').last<String>()
fun stored(s: String): String {
    val parts = s.split('/')
    return parts.first()
}
