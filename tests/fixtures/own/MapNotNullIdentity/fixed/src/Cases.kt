package p

fun positiveIt(xs: List<String?>): List<String> = xs.filterNotNull()

fun positiveNamed(xs: List<String?>): List<String> = xs.filterNotNull()

fun negativeTransform(xs: List<String>): List<Int> = xs.mapNotNull { it.toIntOrNull() }
