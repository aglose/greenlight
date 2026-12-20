package fixtures.countforexistence

@Suppress("CountForExistence")
fun suppressed(codes: List<Int>): Boolean = codes.count { it >= 500 } > 0
