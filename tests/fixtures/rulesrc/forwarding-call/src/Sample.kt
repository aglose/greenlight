package sample

class Name
class Count

fun save(input: Name) {}
fun save(other: Count) {}
fun save(input: Name, count: Count) {}

fun forward(input: Name) = save(input)
fun forwardOther(input: Count) = save(input)
fun forwardPair(input: Name, total: Count) = save(input, total)
fun forwardNamed(input: Name, total: Count) = save(count = total, input = input)
fun forwardLocal(input: Name) {
    val copy = input
    save(copy)
}
