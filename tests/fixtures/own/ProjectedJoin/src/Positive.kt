package fixtures.projectedjoin.positive

enum class Role { ADMIN, GUEST }

data class User(val name: String, val id: Int, val role: Role)

const val SEP = "; "

fun names(users: List<User>): String = users.map { it.name }.joinToString() // EXPECT

fun namesUpper(users: List<User>): String = users.map { it.name.uppercase() }.joinToString(", ") // EXPECT

fun bracketed(users: Set<User>): String =
    users.map { u -> u.name }.joinToString(separator = "|", prefix = "[", postfix = "]") // EXPECT

fun constSeparator(users: List<User>): String = users.map { it.name }.joinToString(SEP) // EXPECT

fun lazyNames(users: Sequence<User>): String = users.map { it.name }.joinToString("\n") // EXPECT

fun fromArray(users: Array<User>): String = users.map { "${it.name}#${it.id}" }.joinToString(" ") // EXPECT

fun multiline(users: List<User>): String =
    users
        .map { it.name.trim() }
        .joinToString(separator = " / ")

fun parameterSeparator(users: List<User>, sep: String): String {
    val open = "<"
    return users.map { it.name }.joinToString(sep, prefix = "$open$sep") // EXPECT
}
