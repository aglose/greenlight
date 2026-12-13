package sample

fun use(value: Any?) = value

val topLevel = "t"

fun shadowLocal(name: String) {
    use(name)
    val name = 1
    use(name)
}

fun shadowLambda(name: String) {
    use(name)
    listOf("x").forEach { name -> use(name) }
    listOf("y").forEach { use(it) }
    listOf("z").forEach { use(name) }
}

fun outer(name: String) {
    fun inner(name: String) {
        use(name)
    }
    use(name)
    inner(name)
}

fun loops(name: String) {
    for (name in listOf(1)) use(name)
    use(name)
}

fun catches(error: String) {
    try {
        use(error)
    } catch (error: Exception) {
        use(error)
    }
}

class Holder(val held: String, plain: String) {
    val copy = use(plain)
    val copyHeld = use(held)

    init {
        use(held)
    }

    fun member(held: String) = use(held)
    fun memberProp() = use(held)
    fun top() = use(topLevel)
    fun lib() = use(emptyList<Int>())
    fun std(): Any? = use(Int.MAX_VALUE)
}

fun qualified(text: String) = use(text.length)
fun namedArgument(text: String) = use(value = text)
fun selfCall(n: Int): Int = if (n > 0) selfCall(n - 1) else n
fun invoke(fn: () -> Unit) = fn()
fun stdlibValue() = use(Unit)

fun assigned(x: Int) {
    var y = x
    y = x
    use(y)
}

fun destructured(pair: Pair<Int, Int>) {
    val (a, b) = pair
    use(a)
    use(b)
}

fun whenSubject(o: Any) = when (val s = o) {
    is String -> use(s)
    else -> use(o)
}

fun smartCast(o: Any) {
    if (o is String) use(o)
}

fun defaultArg(a: Int, b: Int = a) = use(b)

fun String.ext(len: Int) = use(this.length + len)

fun lambdaParam(items: List<String>) = items.map { item -> use(item) }

fun anonymous(items: List<Int>) = items.map(fun(n: Int): Any? { return use(n) })

fun setterTarget(h: Setter) {
    h.x = 1
    use(h)
}

fun propertyRef() = use(::topLevel)
