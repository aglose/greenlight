package fixtures.buildersnapshotforlength

@Suppress("BuilderSnapshotForLength")
fun suppressed(sb: StringBuilder): Boolean = sb.toString().isNotEmpty()
