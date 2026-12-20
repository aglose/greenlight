package fixtures.buildersnapshotforlength

fun hasContent(sb: StringBuilder): Boolean = sb.isNotEmpty()

fun len(sb: StringBuilder): Int = sb.length

fun blank(sb: StringBuffer): Boolean = sb.isBlank()

fun nullable(sb: StringBuilder?): Int? = sb?.length
