package fixtures.projectedjoin.unfixable

data class User(val name: String)

// Reported, no edit: a comment between map and joinToString.
fun commented(users: List<User>): String = users.map { it.name } // names
    .joinToString()

// Reported, no edit: `.` then `?.`.
fun mixed(users: List<User>): String? = users.map { it.name }?.joinToString()

// Reported, no edit: an implicit receiver.
fun List<User>.implicit(): String = map { it.name }.joinToString()

// Reported, no edit: a comment in the lambda.
fun inside(users: List<User>): String = users.map { /* the name */ it.name }.joinToString()
