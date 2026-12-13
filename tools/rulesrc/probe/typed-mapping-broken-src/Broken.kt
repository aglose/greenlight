package mapping

fun target(input: String): Int = input.length
fun target(other: Int): Int = other
fun single(value: String): String = value

fun mismatch(input: Double) = target(input)
fun oneCandidate(input: Int) = single(input)
fun unresolved(input: String) = missing(input)
fun tooMany(input: String) = single(input, input)
fun wrongName(input: String) = single(other = input)
fun missingArgument() = single()
fun unresolvedArgument() = single(missingName)
fun lastVararg(head: String, vararg blocks: () -> Unit) = head
fun trailingVararg(head: String) = lastVararg(head) { }
