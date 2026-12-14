package sample

import kotlin.collections.List
import kotlin.math.max as maximum

fun use(value: Any?) = value

object Single
enum class Shade { Light, Dark }
class WithCompanion {
    companion object {
        const val LIMIT = 3
    }
}

val delegated by lazy { 1 }
val String.extProp: Int get() = length
var counter = 0

class Box(val content: String) {
    var stored: Int = 0
        get() = field + 1
        set(value) {
            field = value
        }

    fun read() = use(content) to use(this.content)
}

@Suppress("unused")
fun reads(input: String, n: Int, items: List<Int>, fn: (Int) -> Int, nullable: String?) {
    use("$input ${input.length}")
    use(input!!)
    use(nullable?.length)
    use(nullable ?: input)
    use(-n)
    use(n as Any)
    use(items[n])
    use(fn(n))
    use(fn.invoke(n))
    when (input) {
        "a" -> use(n)
    }
    if (input is String) use(input)
    use(input.let { it.length })
    use(maximum(n, 1))
    use(Single)
    use(Shade.Light)
    use(WithCompanion.LIMIT)
    use(delegated)
    use(input.extProp)
    use(counter)
    use(::reads)
    use(String::length)
    var local = n
    local += 1
    local++
    counter = local
    use(local)
    val lambda = { a: Int -> a + n }
    use(lambda(n))
    fun localFun(m: Int) = m + n
    use(localFun(n))
    use(listOf(n).map { inner -> listOf(inner).map { inner } })
    use(listOf(1).map { it + listOf(2).sumOf { it } })
    return use(input).let { }
}

fun returns(input: String): String {
    return input
}

fun block(input: String) = run {
    input
}

fun more(input: String, flag: Boolean, items: List<Int>, e: Exception, n: Int) {
    use((input))
    use("${input}")
    use(!flag)
    use(+n)
    use(n in items)
    use(n..n)
    use(flag && flag)
    use(input as? String)
    if (flag) use(n)
    while (flag) break
    do {
    } while (flag)
    for (i in items) use(i)
    when {
        flag -> use(n)
    }
    when (n) {
        in items -> use(n)
        n -> use(n)
    }
    use(items.map { return@map n })
    if (n > 0) throw e
}

fun assignParameter(input: String) {
    var shadow = input
    shadow = input
    shadow += input
    use(shadow)
}

class Shadowed(input: String) {
    val input = input.length
    fun read() = use(input)
}

fun objectBody(input: String) = object {
    val held = input
}

fun localClass(input: String) {
    class Local {
        val held = input
    }
    use(Local())
}

fun indexSet(input: MutableList<Int>, n: Int) {
    input[n] = n
    input[n] += n
}
