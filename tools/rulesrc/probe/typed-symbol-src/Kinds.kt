package sample

fun named(input: String, count: Int) = input.length + count

class Plain(plain: String, val prop: String, var mutable: Int) {
    val fromInit = plain.length

    init {
        println(plain)
    }

    fun member() = prop.length + mutable

    constructor(other: Int) : this("x", "y", other)
}

fun lambdas() {
    val explicit = { value: String -> value.length }
    listOf("a").forEach { item -> println(item) }
    mapOf(1 to "a").forEach { (key, value) -> println(key + value.length) }
    listOf(1).forEach { _ -> }
    listOf("b").forEach { println(it) }
    for (loop in listOf(1)) println(loop)
    for ((first, second) in listOf(1 to 2)) println(first + second)
    try {
        println(explicit)
    } catch (error: Exception) {
        println(error)
    }
    val anon = fun(anonParam: Int): Int { return anonParam }
    println(anon)
}

class Setter {
    var x: Int = 0
        set(newValue) {
            field = newValue
        }
}

fun varargs(vararg items: String) = items.size

fun `back ticked`(`in put`: String) = `in put`

context(ctx: String)
fun withContext() = ctx.length

enum class Color(val rgb: Int) { Red(1) }

data class Point(val x: Int, val y: Int)
