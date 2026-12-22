package test.pkg

import androidx.annotation.GuardedBy
import java.util.concurrent.locks.Lock
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds

@JvmInline value class Wrapped(val value: Int)

class Receivers(private val byName: Map<String, ReentrantLock>) {
    private val lock = ReentrantLock()
    private val locks = listOf(ReentrantLock())
    private val monitor = Any()

    @GuardedBy("lock") private var x = 0
    @GuardedBy("lock") private var duration: Duration = 1.seconds
    @GuardedBy("lock") private var unsigned = 1u
    @GuardedBy("lock") private var wrapped = Wrapped(1)
    @GuardedBy("lock") var publicWrapped = Wrapped(1)
    @GuardedBy("lock") private fun takesWrapped(w: Wrapped) {}
    @GuardedBy("lock") private fun returnsWrapped() = Wrapped(1)
    @GuardedBy("lock") private inline fun <reified T> reified() {}
    @GuardedBy("lock") private inline fun inlined(block: () -> Unit) = block()
    @GuardedBy("lock") @JvmSynthetic fun synthetic() {}
    @GuardedBy("lock") private infix fun infixed(o: Int) = o
    @GuardedBy("lock") private operator fun plus(o: Int) = o
    @GuardedBy("lock") private operator fun get(o: Int) = o
    @GuardedBy("lock") private operator fun invoke(o: Int) = o
    @GuardedBy("lock") private fun Int.extended() = 1
    @get:GuardedBy("lock") private val Int.extension get() = 1
    @GuardedBy("lock") private fun <T> generic(t: T) = t
    @GuardedBy("lock") private suspend fun suspended() {}
    @GuardedBy("lock") private fun vararged(vararg xs: Int) {}
    @GuardedBy("lock") private val lambda: () -> Unit = {}
    @GuardedBy("itself") private val self = ReentrantLock()
    @GuardedBy("self") private val bySelf = ReentrantLock()

    fun unusual(o: Receivers) {
        println(duration)
        duration = 2.seconds
        println(unsigned)
        unsigned++
        println(wrapped)
        println(publicWrapped)
        takesWrapped(Wrapped(1))
        returnsWrapped()
        reified<String>()
        inlined { x++ }
        synthetic()
        this infixed 1
        this.infixed(1)
        this + 1
        this[1]
        this(1)
        o(1)
        invoke(1)
        1.extended()
        1.extension
        generic(1)
        vararged(1, x)
        lambda()
        lambda.invoke()
        with(1) { extended() + extension }
        with(o) { x + generic(2) }
        o.run { x }
    }

    suspend fun suspending() = suspended()

    fun arrays(key: String, i: Int) {
        locks[i].withLock { x++ }
        locks[i].withLock {
            x++
        }
        byName[key]!!.withLock {
            x++
        }
        byName.getValue(key).withLock {
            // a comment
            x++
        }
        lockFor(key).withLock {
            x++
        }
        (byName[key] ?: lock).withLock { x++ }
        locks[i].lock()
        locks.first().withLock { x++ }
        synchronized(locks[i]) { x++ }
        synchronized(lockFor(key)) { x++ }
        synchronized(byName[key]!!) { x++ }
        synchronized(byName[key] ?: lock) { x++ }
        byName[key]?.withLock { x++ }
        byName[key]?.let { it.withLock { x++ } }
        for (l in locks) l.withLock { x++ }
    }

    private fun lockFor(key: String) = byName.getValue(key)

    fun itself() {
        self.lock()
        try {
            self.isLocked
        } finally {
            self.unlock()
        }
        self.withLock { self.isLocked; bySelf.isLocked }
        synchronized(self) { self.isLocked; bySelf.isLocked }
        self.isLocked
        bySelf.isLocked
    }

    @GuardedBy("byClass") private var unresolved = 0
    @GuardedBy("Receivers.class") private var byClass = 0

    fun classes(o: Receivers) {
        synchronized(Receivers::class.java) { byClass++ }
        synchronized(this::class.java) { byClass++ }
        synchronized(this.javaClass) { byClass++ }
        synchronized(javaClass) { byClass++ }
        synchronized(o.javaClass) { byClass++ }
        synchronized(Receivers::class.javaObjectType) { byClass++ }
        synchronized(test.pkg.Receivers::class.java) { byClass++ }
        synchronized(Lock::class.java) { byClass++ }
        val c = Receivers::class.java
        synchronized(c) { byClass++ }
    }

    fun values(p: Receivers, a: Array<Receivers>) {
        for (o in a) {
            synchronized(o.monitor) { x++ }
            o.lock.withLock { o.x++ }
        }
        a.forEach { o -> o.lock.withLock { o.x++ } }
        a.forEach { it.lock.withLock { it.x++ } }
        a[0].lock.withLock { a[0].x++ }
        p.lock.withLock { p.apply { x++ } }
        val (q, r) = a
        q.lock.withLock { q.x++ }
        synchronized(q.lock) { q.x++ }
        synchronized(a[0].lock) { a[0].x++ }
        a.forEach { synchronized(it.lock) { it.x++ } }
        try {
        } catch (e: Exception) {
            synchronized(e) { }
        }
        val late: Any
        late = Any()
        synchronized(late) { x++ }
        var changing = Any()
        synchronized(changing) { x++ }
        synchronized(p) { }
    }
}

class SelfLock : ReentrantLock() {
    @GuardedBy("this") private var x = 0

    fun f() {
        withLock { x++ }
        this.withLock { x++ }
        lock()
        x++
        synchronized(this) { x++ }
    }
}

enum class Entries(val lock: Any) {
    A(Any()) {
        @GuardedBy("this") private var x = 0
        @GuardedBy("lock") private var y = 0
        override fun f() {
            x++
            y++
            synchronized(this) { x++ }
            synchronized(lock) { y++ }
            synchronized(A) { b++ }
        }
    },
    B(Any());

    @GuardedBy("A") protected var b = 0

    open fun f() {
        synchronized(A) { b++ }
        synchronized(Entries.A) { b++ }
        synchronized(B) { b++ }
    }
}

val anonymous = object : Runnable {
    private val monitor = Any()
    @GuardedBy("this") private var x = 0
    @GuardedBy("monitor") private var y = 0
    @GuardedBy("this") private fun f() {}

    override fun run() {
        x++
        y++
        f()
        synchronized(this) { x++; f() }
        synchronized(monitor) { y++ }
    }
}

fun inFunction() {
    val o = object {
        private val monitor = Any()
        @GuardedBy("this") var x = 0
        @GuardedBy("monitor") private var y = 0
        @GuardedBy("this") fun f() {}

        fun g() {
            x++
            y++
            f()
            synchronized(this) { x++; f() }
            synchronized(monitor) { y++ }
        }
    }
    o.x++
    o.f()
    synchronized(o) { o.f() }

    class Local {
        private val monitor = Any()
        @GuardedBy("this") private var x = 0
        @GuardedBy("monitor") private var y = 0

        @Synchronized
        fun f() {
            x++
            y++
            synchronized(monitor) { y++ }
        }
    }
}
