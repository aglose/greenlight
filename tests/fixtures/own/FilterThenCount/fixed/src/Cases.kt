package p

fun posSize(xs: List<Int>): Int = xs.count { it > 0 }

fun posCount(xs: List<Int>): Int = xs.count { it > 0 }

fun nullablePos(xs: List<Int>?): Int? = xs?.count { it > 0 }

fun mixedSafe(xs: List<Int>?): Int = xs?.filter { it > 0 }.orEmpty().size

fun alreadyGood(xs: List<Int>): Int = xs.count { it > 0 }
