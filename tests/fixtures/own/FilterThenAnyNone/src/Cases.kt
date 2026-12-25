package p

fun hasPos(xs: List<Int>): Boolean = xs.filter { it > 0 }.isNotEmpty()

fun noPos(xs: List<Int>): Boolean = xs.filter { it > 0 }.isEmpty()

fun anyPos(xs: List<Int>): Boolean = xs.filter { it > 0 }.any()

fun nonePos(xs: List<Int>): Boolean = xs.filter { it > 0 }.none()

fun sideEffect(xs: List<Int>, log: MutableList<Int>): Boolean = xs.filter { log.add(it); it > 0 }.isNotEmpty()

fun alreadyGood(xs: List<Int>): Boolean = xs.any { it > 0 }
