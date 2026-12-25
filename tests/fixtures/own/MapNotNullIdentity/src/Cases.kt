package p

fun positiveIt(xs: List<String?>): List<String> = xs.mapNotNull { it }

fun positiveNamed(xs: List<String?>): List<String> = xs.mapNotNull { item -> item }

fun negativeTransform(xs: List<String>): List<Int> = xs.mapNotNull { it.toIntOrNull() }
