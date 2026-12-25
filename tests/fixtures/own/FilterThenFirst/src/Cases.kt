package p

fun firstPos(xs: List<Int>): Int? = xs.filter { it > 0 }.firstOrNull()

fun firstPosBang(xs: List<Int>): Int = xs.filter { it > 0 }.first()

fun sideEffect(xs: List<Int>, log: MutableList<Int>): Int? = xs.filter { log.add(it); it > 0 }.firstOrNull()

fun alreadyGood(xs: List<Int>): Int? = xs.firstOrNull { it > 0 }
