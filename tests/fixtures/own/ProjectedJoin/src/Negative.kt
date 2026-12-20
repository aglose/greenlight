package fixtures.projectedjoin.negative

data class User(val name: String, val id: Int, val nickname: String?)

suspend fun load(u: User): String = u.name

// A suspend call in the lambda: map's lambda is inline, joinToString's transform is not.
suspend fun loaded(users: List<User>): String = users.map { load(it) }.joinToString()

// `limit`: map projects every element, the fused form only the first `limit`.
fun limited(users: List<User>): String = users.map { it.name }.joinToString(limit = 2)

// joinToString already has a transform.
fun twice(users: List<User>): String = users.map { it.name }.joinToString { it.lowercase() }

// The projection needs the index.
fun indexed(users: List<User>): String = users.mapIndexed { i, u -> "$i:${u.name}" }.joinToString()

// CharSequence.map: a String has no joinToString.
fun safeName(name: String): String = name.map { if (it.isLetterOrDigit()) it else '_' }.joinToString("")

// Map.map: a Map has no joinToString.
fun pairs(m: Map<String, Int>): String = m.map { "${it.key}=${it.value}" }.joinToString("&")

// joinTo a caller's Appendable.
fun into(users: List<User>, sb: StringBuilder): StringBuilder = users.map { it.name }.joinTo(sb)

// The mapped list is used again.
fun reused(users: List<User>): String {
    val names = users.map { it.name }
    return names.joinToString() + names.size
}

// Nullable element type: the fused transform must return a non-null CharSequence.
fun nicknames(users: List<User>): String = users.map { it.nickname }.joinToString()

// A non-local return: legal in map's inline lambda, illegal in joinToString's transform.
fun guarded(users: List<User>): String {
    return users.map { if (it.id < 0) return "invalid"; it.name }.joinToString()
}

// The separator is computed by a call: fusing would evaluate it before the projections.
var calls = 0
fun nextSeparator(): String { calls++; return "," }
fun computedSeparator(users: List<User>): String = users.map { it.name }.joinToString(nextSeparator())

// Inside an inline function, an inline parameter cannot be called from a non-inline lambda.
inline fun <T> render(items: List<T>, show: (T) -> String): String = items.map { show(it) }.joinToString()

// The lambda reads a local var: a non-inline lambda captures it in a Ref (smart casts change).
fun counter(users: List<User>): String {
    var prefix: String? = null
    if (users.isNotEmpty()) prefix = ">"
    return users.map { (prefix ?: "") + it.name }.joinToString()
}

// Explicit type arguments.
fun explicit(users: List<User>): String = users.map<User, CharSequence> { it.name }.joinToString()

// A user-defined map.
class Names(private val all: List<String>) {
    fun map(f: (String) -> String): List<String> = all.map(f)
}
fun custom(n: Names): String = n.map { it.trim() }.joinToString()

// An open projection type: an instance could be a CharSequence.
open class Label(val text: String)
fun labels(users: List<User>): String = users.map { Label(it.name) }.joinToString()

// A break out of the lambda's loop.
fun breaks(groups: List<List<User>>): String {
    var out = ""
    for (g in groups) {
        out += g.map { if (it.id < 0) break; it.name }.joinToString()
    }
    return out
}

// An identity map is RedundantHigherOrderMapUsage's.
fun identity(names: List<String>): String = names.map { it }.joinToString()

// A var separator.
var separator = ","
fun varSeparator(users: List<User>): String = users.map { it.name }.joinToString(separator)

// A suspend call in a lambda nested in map's.
suspend fun nested(groups: List<List<User>>): String = groups.map { g -> g.map { load(it) }.joinToString() }.joinToString()

// An implicit receiver: `joinToString` there could bind to a member of the enclosing class.
fun List<User>.implicit(): String = map { it.name }.joinToString()
