package p

fun posSize(xs: List<Int>): Int = xs.filter { it > 0 }.size

fun posCount(xs: List<Int>): Int = xs.filter { it > 0 }.count()

fun nullablePos(xs: List<Int>?): Int? = xs?.filter { it > 0 }?.size

fun mixedSafe(xs: List<Int>?): Int = xs?.filter { it > 0 }.orEmpty().size

fun alreadyGood(xs: List<Int>): Int = xs.count { it > 0 }
