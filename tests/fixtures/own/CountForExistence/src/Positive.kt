package fixtures.countforexistence

fun hasErrors(codes: List<Int>): Boolean = codes.count { it >= 500 } > 0

fun hasAtLeastOne(codes: List<Int>): Boolean = codes.count { it >= 500 } >= 1

fun flippedAny(codes: List<Int>): Boolean = 0 < codes.count { it >= 500 }

fun noErrors(codes: List<Int>): Boolean = codes.count { it >= 500 } == 0

fun leZero(codes: List<Int>): Boolean = codes.count { it >= 500 } <= 0

fun nonZero(codes: List<Int>): Boolean = codes.count { it >= 500 } != 0
