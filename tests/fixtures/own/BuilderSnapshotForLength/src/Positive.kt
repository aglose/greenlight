package fixtures.buildersnapshotforlength

fun hasContent(sb: StringBuilder): Boolean = sb.toString().isNotEmpty()

fun len(sb: StringBuilder): Int = sb.toString().length

fun blank(sb: StringBuffer): Boolean = sb.toString().isBlank()

fun nullable(sb: StringBuilder?): Int? = sb?.toString()?.length
