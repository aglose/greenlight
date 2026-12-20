package fixtures.enumvaluesallocation

enum class Mode { A, B }

// Already entries.
fun okCount(): Int = Mode.entries.size

fun okLoop() {
    for (m in Mode.entries) println(m)
}

// Returned as Array<Mode> — entries is List<Mode>, not Array<Mode>.
fun asArray(): Array<Mode> = Mode.values()

// Non-enum class with values().
class Holder {
    companion object {
        fun values(): List<Int> = listOf(1, 2)
    }
}
fun nonEnum(): Int = Holder.values().size
