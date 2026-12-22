package test.pkg

import android.annotation.SuppressLint
import androidx.annotation.GuardedBy
import java.util.concurrent.locks.Lock
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock
import kotlin.properties.Delegates
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext

class Point(@JvmField var x: Int, var y: Int) {
    operator fun component1() = x
    operator fun component2() = y
    operator fun plusAssign(o: Point) { x += o.x }
    operator fun inc() = this
}

class Writes {
    private val lock = Any()

    @GuardedBy("lock") private var p = Point(0, 0)
    @GuardedBy("lock") private var array = IntArray(3)
    @GuardedBy("lock") private val map = HashMap<String, Point>()
    @get:GuardedBy("lock") val got = mutableListOf<Int>()
    @set:GuardedBy("lock") var put = mutableListOf<Int>()
    @get:GuardedBy("lock") @set:GuardedBy("lock") var both = 0
    @field:[GuardedBy("lock") Volatile] private var listed = 0
    @[GuardedBy("lock") Volatile] private var bracketed = 0
    @get:[GuardedBy("lock") JvmName("gotNamed")] val named = 0
    @GuardedBy("lock") private val observed by Delegates.observable(0) { _, _, _ -> }

    fun writes() {
        p.x = 1
        p.y = 1
        p.x++
        p++
        ++p
        p.x += 1
        p += p
        val (a, b) = p
        array[0] = 1
        array[0]++
        array[array[0]] += array.size
        (array)[0] = 1
        (listed) = 1
        listed = listed
        listed++
        --listed
        -listed
        !(listed == 1)
        map["a"] = p
        map["a"]!!.x = 1
        map["a"]?.y = 1
        got += 1
        got.add(1)
        got[0] = 1
        put += 1
        put.add(1)
        put = got
        put[0] = 1
        both += 1
        both++
        both = both
        bracketed++
        named
        observed
        println(a + b)
    }

    fun expressions(o: Any?): Any? {
        if (listed == 1) return listed
        listed.let { return@let it }
        listed in 1..listed
        listed..listed
        listed is Int
        listed as Int
        (listed as? Int) ?: listed
        "$listed ${listed} ${p.x}"
        val f = { a: Int -> listed + a }
        f(listed)
        for (i in 0 until listed) println(i)
        for (i in array.indices) array[i] = i
        do { val n = listed } while (n > listed)
        when (listed) { 1 -> listed; listed -> 2; in 1..listed -> 3; !in array -> 4 }
        when (val l = listed) { is Int -> l }
        when { listed == 1 -> 1; else -> throw IllegalStateException("$listed") }
        label@ for (i in 0..3) { if (listed == i) break@label }
        try { throw RuntimeException("$listed") } catch (e: Exception) { listed } finally { listed }
        object : Comparable<Int> { override fun compareTo(other: Int) = listed }
        return if (o is Int) listed else o ?: listed
    }

    fun held() = synchronized(lock) {
        if (listed == 1) return@synchronized listed
        listOf(1).forEach { n -> if (n == listed) return@forEach }
        array.forEachIndexed { i, _ -> array[i] = listed }
        map.forEach { (k, v) -> println("$k $v $listed") }
        map.entries.sortedBy { it.value.x + listed }
        map.entries.associate { it.key to listed }.mapValues { listed }
        map.keys.asSequence().filter { it.length == listed }.toList()
        val runnable = object : Runnable { override fun run() { listed++ } }
        runnable.run()
        lazy { listed }
        runCatching { listed }.onFailure { listed }.getOrElse { listed }
        takeIf { listed == 1 }?.listed
        lock.also { listed }
        lock.apply { listed }
        listed.coerceAtLeast(listed)
        maxOf(listed, listed)
        requireNotNull(p) { "$listed" }
        listed
    }

    suspend fun suspending() {
        withContext(Dispatchers.IO) { listed++ }
        coroutineScope { listed++ }
        synchronized(lock) { listed++ }
        flow { emit(listed) }
        runBlocking { listed }
    }

    fun inlined() {
        synchronized(lock) {
            params(a = { listed }, b = listed)
            params(b = listed, a = { listed })
            params({ listed }, listed)
            noinlined({ listed }) { listed }
            crossed({ listed }) { listed }
            plain { listed }
            withDefault { listed }
            withDefault(1) { listed }
        }
    }

    private inline fun params(a: () -> Int, b: Int) = a() + b
    private inline fun noinlined(noinline a: () -> Int, b: () -> Int) = a() + b()
    private inline fun crossed(crossinline a: () -> Int, b: () -> Int) = run { Runnable { a() } } to b()
    private fun plain(a: () -> Int) = a()
    private inline fun withDefault(n: Int = 0, a: () -> Int) = a() + n

    @SuppressLint("GuardedBy") fun suppressed() { listed++ }
    @Suppress("GuardedBy") fun suppressedToo() { listed++ }
    fun suppressedStatement() {
        @SuppressLint("GuardedBy") val a = listed
        //noinspection GuardedBy
        listed++
        println(a)
    }

    @SuppressLint("GuardedBy") @GuardedBy("nothing") private var suppressedGuard = 0
    @Suppress("GuardedBy") @GuardedBy("lock") var suppressedAccessors = 0
}

class Tries(private val lock: Lock, private val other: ReentrantLock) {
    @GuardedBy("lock") private var x = 0
    @GuardedBy("other") private var y = 0

    fun ifTry() {
        if (lock.tryLock()) {
            try { x++ } finally { lock.unlock() }
        }
        x++
        if (lock.tryLock()) {
            x++
            lock.unlock()
        }
        x++
    }

    fun branches(b: Boolean) {
        if (b) lock.lock()
        x++
        if (b) lock.unlock()
        x++
    }

    fun whenLock(n: Int) {
        when (n) {
            1 -> lock.lock()
            2 -> { other.lock(); y++ }
        }
        x++
        y++
    }

    fun both() {
        lock.lock()
        try {
            other.lock()
            try { x++; y++ } finally { other.unlock() }
            x++
            y++
        } finally {
            lock.unlock()
        }
        x++
        y++
    }

    fun bothInOne() {
        lock.lock()
        other.lock()
        try { x++; y++ } finally { other.unlock(); lock.unlock() }
        x++; y++
    }

    fun conditional() {
        lock.lock()
        try { x++ } finally { if (other.isHeldByCurrentThread) other.unlock(); lock.unlock() }
    }

    fun safely() {
        lock.lock()
        try { x++ } finally { runCatching { lock.unlock() } }
        x++
    }

    fun inLambda() {
        lock.lock()
        try { listOf(1).forEach { x++ }; Runnable { x++ }.run() } finally { lock.unlock() }
        Runnable { lock.lock(); try { x++ } finally { lock.unlock() } }.run()
        Runnable { lock.lock(); x++; lock.unlock() }.run()
        lock.lock().also { x++ }
    }

    fun reassigned(l: Lock) {
        val mine = lock
        mine.lock()
        try { x++ } finally { mine.unlock() }
        l.withLock { x++ }
        mine.withLock { x++ }
        with(lock) { lock(); x++; unlock() }
        with(lock) { withLock { x++ } }
        lock.apply { lock() }
        x++
        lock.run { withLock { x++ } }
    }

    fun nested() = lock.withLock { other.withLock { x + y } + y } + x

    fun tryWithout() {
        try { lock.lock(); x++ } finally { lock.unlock() }
        try { x++ } catch (e: Exception) { x++ } finally { x++ }
        val r = try { lock.lock(); x } finally { lock.unlock() }
        println(r)
    }
}
