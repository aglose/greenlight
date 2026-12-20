package fixtures.projectedjoin.positive

enum class Role { ADMIN, GUEST }

data class User(val name: String, val id: Int, val role: Role)

const val SEP = "; "

fun names(users: List<User>): String = users.joinToString { it.name } // EXPECT

fun namesUpper(users: List<User>): String = users.joinToString(", ") { it.name.uppercase() } // EXPECT

fun bracketed(users: Set<User>): String =
    users.joinToString(separator = "|", prefix = "[", postfix = "]") { u -> u.name } // EXPECT

fun constSeparator(users: List<User>): String = users.joinToString(SEP) { it.name } // EXPECT

fun lazyNames(users: Sequence<User>): String = users.joinToString("\n") { it.name } // EXPECT

fun fromArray(users: Array<User>): String = users.joinToString(" ") { "${it.name}#${it.id}" } // EXPECT

fun multiline(users: List<User>): String =
    users
        .joinToString(separator = " / ") { it.name.trim() }

fun parameterSeparator(users: List<User>, sep: String): String {
    val open = "<"
    return users.joinToString(sep, prefix = "$open$sep") { it.name } // EXPECT
}
