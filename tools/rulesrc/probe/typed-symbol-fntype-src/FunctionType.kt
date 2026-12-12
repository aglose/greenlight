package sample

fun use(value: Any?) = value

val fnType: (fnParam: Int) -> Unit = {}
val unnamedFnType: (Int) -> Unit = {}

fun lambdaArg(fn: (Int) -> Int) = use(fn)

fun invoke(fn: () -> Unit) = fn()
