package p

fun hasPos(xs: List<Int>): Boolean = xs.any { it > 0 }

fun noPos(xs: List<Int>): Boolean = xs.none { it > 0 }

fun anyPos(xs: List<Int>): Boolean = xs.any { it > 0 }

fun nonePos(xs: List<Int>): Boolean = xs.none { it > 0 }

fun sideEffect(xs: List<Int>, log: MutableList<Int>): Boolean = xs.filter { log.add(it); it > 0 }.isNotEmpty()

fun alreadyGood(xs: List<Int>): Boolean = xs.any { it > 0 }
