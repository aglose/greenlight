package fixtures.buildersnapshotforlength

// Non-builder receiver.
fun anyLen(x: Any): Int = x.toString().length

// Actually needs String.
fun snap(sb: StringBuilder): String = sb.toString()

// Already direct.
fun direct(sb: StringBuilder): Boolean = sb.isNotEmpty() && sb.length > 0

// Nullable receiver with ordinary dot: b.toString().length returns 4 for null and b.length won't compile!
fun nullableDot(b: StringBuilder?): Int = b.toString().length
fun nullableDotBlank(b: StringBuffer?): Boolean = b.toString().isBlank()
