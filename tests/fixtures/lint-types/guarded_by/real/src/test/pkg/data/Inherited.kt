package test.pkg.data

import androidx.annotation.*
import javax.annotation.concurrent.GuardedBy as JavaxGuardedBy

abstract class BaseStore<T> {
    protected val lock = Any()
    protected open val openLock = Any()
    protected abstract val abstractLock: Any

    @GuardedBy("lock") protected var items: List<T> = emptyList()
    @GuardedBy("lock") protected val index = HashMap<String, T>()
    @GuardedBy("openLock") protected var byOpen = 0
    @GuardedBy("abstractLock") protected var byAbstract = 0

    @GuardedBy("lock") protected abstract fun load(): T
    @GuardedBy("lock") protected open fun save(t: T) { items = items + t }

    fun all() = synchronized(lock) { items }
    fun allUnsafe() = items
}

class UserStore : BaseStore<String>() {
    override val openLock = Any()
    override val abstractLock = Any()

    @GuardedBy("lock") private var users = 0

    override fun load(): String {
        users++
        return items.first()
    }

    @GuardedBy("lock")
    override fun save(t: String) {
        super.save(t)
        users++
        items = items + t
        index[t] = t
        byOpen++
        synchronized(openLock) { byOpen++ }
        byAbstract++
    }

    fun run() {
        save("")
        load()
        this.save("")
        synchronized(lock) { save(load()); index.clear() }
        synchronized(super.lock) { save("") }
        index.values.forEach { println(it) }
    }
}

fun useStore(s: UserStore) = s.all().map { s.allUnsafe() }

sealed interface Node {
    val lock: Any

    class Leaf(override val lock: Any) : Node {
        @GuardedBy("lock") var value = 0
            @Synchronized get
            private set

        fun f() {
            value++
            synchronized(lock) { value++ }
        }
    }

    class Branch(@GuardedBy("lock") private val children: MutableList<Node>, override val lock: Any) : Node {
        fun add(n: Node) { children.add(n) }
        fun addAll(b: Branch) = synchronized(lock) { children += b.children }
        fun addHeld(b: Branch) = synchronized(b.lock) { children += b.children }
        fun walk() { children.forEach { if (it is Branch) println(it.children) } }
        fun cast(n: Node) { synchronized(n.lock) { (n as Branch).children.clear() } }
        fun smart(n: Node) { if (n is Branch) synchronized(n.lock) { n.children.clear() } }
    }
}

class Mixed<T>(val value: T, @JavaxGuardedBy("this") private var javax: T?) {
    @androidx.annotation.GuardedBy("this") private var qualified = 0
    @GuardedBy("this") private var generic: Map<String, List<T>> = emptyMap()
    @get:GuardedBy("this") val computed get() = qualified + 1
    @set:GuardedBy("this") var written = 0
    @setparam:GuardedBy("this") var parameter = 0
    @property:GuardedBy("this") var property = 0

    fun f(o: Mixed<T>) {
        javax = null
        qualified++
        generic[""]?.first()
        computed
        written = o.written
        o.written = 1
        parameter = 2
        property = 1
        synchronized(this) { javax = o.javax; computed; written = 1 }
        synchronized(o) { o.computed; computed; o.written = 1 }
        o.synchronizedBlock { o.computed }
    }

    inline fun <R> synchronizedBlock(block: () -> R): R = synchronized(this) { block() }

    @Synchronized fun extensionLike() = with(this) { computed }
    @Synchronized fun letIt() = let { it.computed }
    @Synchronized fun other(o: Mixed<T>) = o.computed
    @Synchronized private fun lambda() { listOf(1).forEach { qualified++ }; listOf(1).asSequence().forEach { qualified++ } }
}

typealias StringMixed = Mixed<String>

fun StringMixed.extension() = computed
fun <T> Mixed<T>.extensionHeld() = synchronized(this) { computed }
val Mixed<*>.asProperty get() = computed
