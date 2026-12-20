package fixtures.projectedjoin.reported

// Reported without an edit: the projection is not a CharSequence (the fix adds `.toString()`),
// or the argument is a callable reference.

enum class Role { ADMIN, GUEST }

data class User(val name: String, val id: Int, val role: Role)

fun ids(users: List<User>): String = users.map { it.id }.joinToString(",") // EXPECT

fun roles(users: List<User>): String = users.map { it.role }.joinToString() // EXPECT

fun byReference(names: List<String>): String = names.map(String::trim).joinToString()
