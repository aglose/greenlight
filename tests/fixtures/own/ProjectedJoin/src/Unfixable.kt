package fixtures.projectedjoin.unfixable

data class User(val name: String)

// Reported, no edit: a comment between map and joinToString.
fun commented(users: List<User>): String = users.map { it.name } // names
    .joinToString()

// Reported, no edit: `.` then `?.`.
fun mixed(users: List<User>): String? = users.map { it.name }?.joinToString()

// Reported, no edit: a comment in the lambda.
fun inside(users: List<User>): String = users.map { /* the name */ it.name }.joinToString()

// Reported, no edit: arguments that are not literals run before the projections, not after.
fun parameterSeparator(users: List<User>, sep: String): String {
    val open = "<"
    return users.map { it.name }.joinToString(sep, prefix = "$open$sep")
}

fun mutatedSeparator(users: List<User>): String {
    val sep = StringBuilder()
    return users.map { sep.append("-"); it.name }.joinToString(sep)
}

fun templatePrefix(users: List<User>): String {
    val buf = StringBuilder("start")
    return users.map { buf.append(it.name); it.name }.joinToString(prefix = "$buf")
}

// Reported, no edit: a `CharSequence` that is not a `String` (the joined text reads it later).
fun builders(users: List<User>): String {
    val buffer = StringBuilder()
    return users.map { buffer.append(it.name) }.joinToString()
}

// Reported, no edit: a comment in the argument list the edit rewrites.
fun commentedArguments(users: List<User>): String = users.map { it.name }.joinToString(/* defaults */)
