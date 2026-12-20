package fixtures.countforexistence

// Comparing against 2 needs the real count.
fun atLeastTwo(codes: List<Int>): Boolean = codes.count { it >= 500 } >= 2

// Exact equality with 1 needs the real count.
fun exactlyOne(codes: List<Int>): Boolean = codes.count { it >= 500 } == 1

// Safe call changes nullability.
fun nullable(codes: List<Int>?): Boolean = codes?.count { it >= 500 } == 0

// No-predicate count() is size/isNotEmpty, not predicate existence.
fun noPred(codes: List<Int>): Boolean = codes.count() > 0

// Already any/none.
fun already(codes: List<Int>): Boolean = codes.any { it >= 500 } && codes.none { it < 0 }
