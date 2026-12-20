package fixtures.reversedthenfirst.negative

data class Event(val roomId: String, val avatar: String?)

open class Base(open val name: String)

class Lazy {
    val computed: String get() = "x".also { println(it) }
}

// Not a List: an Iterable's lastOrNull { } walks everything forward.
fun set(xs: Set<String?>): String? = xs.reversed().firstOrNull { it != null }

// CharSequence.reversed.
fun text(s: String): Char = s.reversed().first()

// The predicate changes the list.
fun removing(items: MutableList<String>): String? = items.reversed().firstOrNull { items.remove(it) }

// A call in the predicate: it may do anything.
fun calling(items: List<String>): String? = items.reversed().firstOrNull { it.isNotEmpty() }

// == calls equals.
fun equality(items: List<Event>): Event? = items.reversed().firstOrNull { it.roomId == "a" }

// An open class's property may be overridden with a getter.
fun open(items: List<Base>): Base? = items.reversed().firstOrNull { it.name != null }

// A property with a getter.
fun getter(items: List<Lazy>): Lazy? = items.reversed().firstOrNull { it.computed != null }

// Not equivalent: the index is into the reversed list.
fun index(items: List<Event>): Int = items.reversed().indexOfFirst { it.avatar != null }

// Not a search after reversed.
fun size(items: List<Event>): Int = items.reversed().size

// A project's own reversed.
class Stack(private val xs: List<Int>) {
    fun reversed(): List<Int> = xs
}
fun own(s: Stack): Int? = s.reversed().firstOrNull()

// A range's reversed (an IntProgression).
fun range(n: Int): Int = (0 until n).reversed().first()

// An interface's property: an implementation may have a getter.
interface Named { val name: String? }
fun named(items: List<Named>): Named? = items.reversed().firstOrNull { it.name != null }
