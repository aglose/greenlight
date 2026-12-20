package fixtures.enumvaluesallocation

enum class Color { RED, GREEN, BLUE }

fun colorCount(): Int = Color.values().size

fun printAll() {
    for (c in Color.values()) println(c)
}

fun names(): List<String> = Color.values().map { it.name }
