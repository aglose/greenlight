package test.pkg.data

import androidx.annotation.GuardedBy
import java.io.Closeable
import java.util.ArrayDeque
import java.util.concurrent.Executor
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.locks.Condition
import java.util.concurrent.locks.ReentrantLock
import java.util.concurrent.locks.ReentrantReadWriteLock
import kotlin.concurrent.read
import kotlin.concurrent.thread
import kotlin.concurrent.withLock
import kotlin.concurrent.write

data class Entry(val key: String, var hits: Int)

class LruCache<K : Any, V : Any>(private val maxSize: Int, private val loader: (K) -> V?) : Closeable {
    private val lock = Any()

    @GuardedBy("lock")
    private val entries = LinkedHashMap<K, V>()

    @GuardedBy("lock")
    private val pending = mutableSetOf<K>()

    @GuardedBy("lock")
    private var size = 0

    @GuardedBy("lock")
    private var closed = false

    @GuardedBy("lock")
    private var last: V? = null

    val count: Int
        get() = synchronized(lock) { size }

    val unsafeCount: Int
        get() = size

    val isEmpty get() = entries.isEmpty()

    operator fun get(key: K): V? {
        synchronized(lock) {
            entries[key]?.let { return it }
            pending += key
        }
        val loaded = loader(key) ?: return null
        return synchronized(lock) {
            pending -= key
            entries[key] = loaded
            size++
            trim()
            loaded
        }
    }

    operator fun set(key: K, value: V) {
        entries[key] = value
        size += 1
        last = value
        pending.remove(key)
        if (key in pending) return
        for (e in entries) println(e)
        for ((k, v) in entries) println("$k=$v of $size and ${entries.size}")
    }

    @GuardedBy("lock")
    private fun trim() {
        while (size > maxSize) {
            val eldest = entries.entries.first()
            entries.remove(eldest.key)
            size--
        }
        pending.forEach { println(it) }
        pending.filter { it != last }.map { entries[it] }
    }

    fun clear() = synchronized(lock) {
        entries.clear()
        size = 0
    }

    fun snapshot(): Map<K, V> = synchronized(lock) { LinkedHashMap(entries) }

    fun leak(): Map<K, V> = entries

    fun maybe(): V? = last ?: synchronized(lock) { last }

    fun chained() = synchronized(lock) { last }?.let { println(size); it }

    fun lengths() = last?.let { println(it) } ?: last.toString()

    fun inWhen(key: K) = when {
        closed -> null
        key in entries -> entries.getValue(key)
        else -> when (val l = last) {
            null -> null
            else -> l
        }
    }

    override fun close() {
        synchronized(lock) {
            if (closed) return
            closed = true
        }
        check(!closed) { "size $size" }
        require(entries.isEmpty())
        trim()
    }

    fun update(key: K, block: (V?) -> V) {
        synchronized(lock) {
            entries[key] = block(entries[key])
            entries.getOrPut(key) { last!! }
            entries.computeIfPresent(key) { _, v -> v }
        }
    }

    fun onThread(executor: Executor) {
        synchronized(lock) {
            executor.execute { size++ }
            thread { size++ }
            Thread { size++ }.start()
            val later = { size }
            later()
        }
        executor.execute { synchronized(lock) { size++ } }
    }
}

class Queue {
    private val lock = ReentrantLock()
    private val notEmpty: Condition = lock.newCondition()

    @GuardedBy("lock") private val items = ArrayDeque<Entry>()
    @GuardedBy("lock") private var waiting = 0
    @field:GuardedBy("lock") @Volatile private var stopped = false

    fun put(e: Entry) = lock.withLock {
        items.addLast(e)
        notEmpty.signal()
    }

    fun take(): Entry {
        lock.lockInterruptibly()
        try {
            waiting++
            while (items.isEmpty()) notEmpty.await()
            return items.removeFirst()
        } finally {
            waiting--
            lock.unlock()
        }
    }

    fun poll(timeout: Long): Entry? {
        if (!lock.tryLock(timeout, TimeUnit.MILLISECONDS)) return null
        try {
            return items.pollFirst()
        } finally {
            lock.unlock()
        }
    }

    fun forgets() {
        lock.lock()
        waiting++
        lock.unlock()
    }

    fun returnsEarly(): Int {
        lock.lock()
        val n = items.size
        lock.unlock()
        return n
    }

    fun nested() {
        lock.lock()
        try {
            try {
                waiting++
            } finally {
                println()
            }
            items.forEach { it.hits++ }
        } catch (e: Exception) {
            waiting = 0
        } finally {
            lock.unlock()
        }
        waiting++
    }

    fun stop() {
        stopped = true
        lock.withLock { stopped = true }
        if (stopped || waiting > 0) println("$stopped")
    }
}

class ReadWrite {
    private val rw = ReentrantReadWriteLock()
    private val readLock = rw.readLock()
    private val writeLock = rw.writeLock()

    @GuardedBy("rw") private var a = 0
    @GuardedBy("writeLock") private var b = 0
    @GuardedBy("readLock") private var c = 0

    fun f() {
        rw.read { a }
        rw.write { a++ }
        a++
        writeLock.withLock { b++; c++ }
        rw.write { b++ }
        readLock.lock()
        try { println(c) } finally { readLock.unlock() }
        b++
    }
}

class Counter {
    private val n = AtomicInteger()
    @GuardedBy("this") private var total = 0L
    @GuardedBy("n") private var other = 0

    @Synchronized fun add(x: Long) { total += x }
    fun sub(x: Long) { total -= x }
    @Synchronized private fun reset() { total = 0; run { total = 1 }; Runnable { total = 2 }.run() }
    fun viaRun() = run { total }
    fun viaThis() = synchronized(this) { total + this.total }
    fun viaApply() = apply { total++ }.also { it.total++ }
    fun viaApplyHeld() = synchronized(this) { apply { total++ }.also { it.total++ } }
    fun compare(o: Counter) = total == o.total
    fun compareHeld(o: Counter) = synchronized(this) { synchronized(o) { total == o.total } }
    fun atomic() = synchronized(n) { other++ }
    override fun equals(other: Any?) = other is Counter && other.total == total
    override fun toString() = "Counter($total)"
    override fun hashCode(): Int = total.hashCode()
}
