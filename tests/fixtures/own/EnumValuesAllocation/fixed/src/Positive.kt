package fixtures.enumvaluesallocation

enum class Color { RED, GREEN, BLUE }

fun colorCount(): Int = Color.entries.size

fun printAll() {
    for (c in Color.entries) println(c)
}

fun names(): List<String> = Color.entries.map { it.name }
