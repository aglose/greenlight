package fixtures.buildersnapshotforlength

// Non-builder receiver.
fun anyLen(x: Any): Int = x.toString().length

// Actually needs String.
fun snap(sb: StringBuilder): String = sb.toString()

// Already direct.
fun direct(sb: StringBuilder): Boolean = sb.isNotEmpty() && sb.length > 0
