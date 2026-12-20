package fixtures.discardedeagermap.negative

// Expression body: the list is the function's result.
fun lengths(xs: List<String>) = xs.map { it.length }

// Assigned.
fun assigned(xs: List<String>): Int {
    val r = xs.map { it.length }
    return r.sum()
}

// The last statement of map's own lambda is that lambda's result.
fun nested(xs: List<Int>, ys: List<Int>): List<List<Int>> = ys.map { y -> xs.map { it + y } }

// A Sequence: lazy, the discarded map runs nothing (IgnoredReturnValue reports it).
fun lazy(xs: List<String>) {
    xs.asSequence().map { println(it) }
}

// Used as a receiver.
fun chained(xs: List<String>) {
    xs.map { it.length }.also { println(it) }
}

// The value of run's lambda is used.
fun viaRun(xs: List<String>): List<Int> = run { xs.map { it.length } }

// kotlin.Result.map, not kotlin.collections.map (PhantomRepositoryImpl.kt:46 shape).
fun result(r: Result<Int>): Result<Unit> = r.map { println(it) }

// kotlin.Result.map as a statement: not the standard library's collection map.
fun resultStatement(r: Result<Int>) {
    r.map { println(it) }
}

// A user-defined map.
class Box(val v: Int) {
    fun map(f: (Int) -> Unit): Box { f(v); return this }
}
fun custom(b: Box) {
    b.map { println(it) }
}

// Returned.
fun returned(xs: List<String>): List<Unit> {
    return xs.map { println(it) }
}

// An argument.
fun argument(xs: List<String>) {
    println(xs.map { it.length })
}

// Identity lambda: RedundantHigherOrderMapUsage (on by default) reports it.
fun identity(xs: List<String>) {
    xs.map { it }
}

// The when is an expression whose value is used.
fun whenValue(xs: List<String>, k: Int): List<Int> = when (k) {
    0 -> xs.map { it.length }
    else -> emptyList()
}

// Last statement of a lambda whose expected result is a type parameter (let returns R): not looked at.
fun viaLet(xs: List<String>) {
    xs.let { list -> list.map { println(it) } }
}

// The last statement of a lambda returning a type parameter (coroutineScope, withContext shape).
fun <R> scoped(block: () -> R): R = block()
fun viaScoped(xs: List<String>) {
    scoped { xs.map { println(it) } }
}

// The if is the function's value.
fun ifValue(xs: List<String>, b: Boolean): List<Unit> = if (b) xs.map { println(it) } else emptyList()

// An operand.
fun operands(xs: List<Int>, ys: List<Int>): List<Int> = xs.map { it + 1 } + ys.map { it - 1 }
