package mapping

fun target(input: String): Int = input.length
fun target(input: String, count: Int): Int = count
fun target(other: Int): Int = other
fun named(first: String, second: String = "d"): String = first + second
fun varargs(vararg items: String): Int = items.size
fun mixed(head: Int, vararg rest: String, tail: Boolean = false): Int = head
fun single(value: String): String = value
fun <T> generic(item: T): T = item
fun String.ext(suffix: String): String = this + suffix
fun trailing(input: String, block: (String) -> Unit) = block(input)
fun defaults(a: Int = 1, b: Int = 2): Int = a + b
fun lastVararg(head: String, vararg blocks: () -> Unit) = head

class Box(val content: String) {
    constructor(a: Int, b: Int) : this("$a$b")
    fun put(item: String): String = item
    fun put(item: Int): Int = item
    operator fun invoke(arg: String): String = arg
    fun self(content: String) = put(content)
}

fun forward(input: String) = target(input)
fun forwardInt(other: Int) = target(other)
fun forwardRenamed(input: Int) = target(input)
fun forwardPair(input: String, count: Int) = target(input, count)
fun forwardNamed(first: String, second: String) = named(second = second, first = first)
fun forwardSwapped(first: String, second: String) = named(second = first, first = second)
fun forwardDefault(first: String) = named(first)
fun forwardVararg(items: String, more: String) = varargs(items, more)
fun forwardSpread(items: Array<String>) = varargs(*items)
fun forwardNamedSpread(items: Array<String>) = varargs(items = items)
fun forwardMixed(head: Int, rest: String) = mixed(head, rest, rest, tail = true)
fun forwardGeneric(item: String) = generic(item)
fun forwardExtension(input: String, suffix: String) = input.ext(suffix)
fun forwardMember(box: Box, item: String) = box.put(item)
fun forwardMemberInt(box: Box, item: Int) = box.put(item)
fun forwardSafe(box: Box?, item: String) = box?.put(item)
fun forwardConstructor(content: String) = Box(content)
fun forwardSecondary(a: Int, b: Int) = Box(a, b)
fun forwardInvokeOperator(box: Box, arg: String) = box(arg)
fun forwardFunctionValue(fn: (String) -> Int, input: String) = fn(input)
fun forwardTrailing(input: String) = trailing(input) { single(it) }
fun forwardLambdaArgument(input: String) = trailing(input, { value -> single(value) })
fun forwardNamedLambda(input: String) = trailing(block = { single(it) }, input = input)
fun forwardLastVararg(head: String) = lastVararg(head, {}, {})
fun forwardParenthesized(input: String) = single((input))
fun forwardLabeled(input: String) = trailing(input, block@{ single(it) })
fun forwardLiteral() = single("x")
fun forwardNoArguments() = defaults()
fun forwardNamedDefaults(b: Int) = defaults(b = b)
fun forwardLibrary(input: String) = input.padStart(3)
fun forwardLibraryTop(input: String, other: String) = maxOf(input, other)
fun forwardListOf(input: String) = listOf(input, input)
fun forwardPrintln(input: String) = println(input)
fun forwardJava(input: String) = Integer.parseInt(input)
fun forwardJavaMember(builder: StringBuilder, input: String) = builder.append(input)
fun forwardElsewhere(input: String) = elsewhere(input)
fun forwardNested(input: String) = single(single(input))
fun forwardLocal(input: String): String {
    fun local(value: String) = value
    return local(input)
}
fun recurse(input: String): String = if (input.isEmpty()) input else recurse(input.drop(1))
fun forwardTypeArgument(item: String) = generic<String>(item)
fun forwardOuter(input: String) = run { single(input) }
