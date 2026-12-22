package test.pkg.casts

import androidx.annotation.GuardedBy
import java.util.concurrent.Semaphore
import java.util.concurrent.TimeUnit
import java.util.concurrent.locks.*
import kotlin.concurrent.*

class MyLock : ReentrantLock() { override fun lock() = super.lock() }
class Del(l: Lock) : Lock by l
class NotLock { fun lock() {}; fun unlock() {}; fun <T> withLock(b: () -> T) = b(); fun acquire() {}; fun release() {} }

class Locks2 {
    private val my = MyLock()
    private val del = Del(my)
    private val not = NotLock()
    private val rw = ReentrantReadWriteLock()
    private val r = rw.readLock()
    private val w: Lock = rw.writeLock()
    private val sem = Semaphore(1)
    private val st = StampedLock()
    private val nul: ReentrantLock? = null
    private val arr = arrayOf(ReentrantLock())

    @GuardedBy("my") private var a = 0
    @GuardedBy("del") private var b = 0
    @GuardedBy("not") private var c = 0
    @GuardedBy("r") private var d = 0
    @GuardedBy("w") private var e = 0
    @GuardedBy("sem") private var f = 0
    @GuardedBy("st") private var g = 0
    @GuardedBy("nul") private var h = 0
    @GuardedBy("rw") private var i = 0
    @GuardedBy("arr") private var j = 0

    fun x1() { my.lock(); try { a++ } finally { my.unlock() }; a++ }
    fun x2() { del.lock(); try { b++ } finally { del.unlock() }; b++ }
    fun x3() { not.lock(); try { c++ } finally { not.unlock() }; not.withLock { c++ } }
    fun x4() { r.withLock { d++ }; rw.read { d++ }; rw.readLock().withLock { d++ }; rw.readLock().lock(); d++ }
    fun x5() { w.withLock { e++ }; rw.write { e++ }; rw.writeLock().withLock { e++ } }
    fun x6() { sem.acquire(); try { f++ } finally { sem.release() }; f++; sem.acquire(1); f++; sem.release(1); f++ }
    fun x7() { if (sem.tryAcquire(1, 2, TimeUnit.SECONDS)) { f++ }; sem.tryAcquire(); f++ }
    fun x8() { g++; val s = st.writeLock(); g++; st.unlockWrite(s) }
    fun x9() { nul?.withLock { h++ }; nul!!.withLock { h++ }; nul?.lock(); h++ }
    fun y1() { if (my.tryLock()) { try { a++ } finally { my.unlock() } } else a++ }
    fun y2() { my.run { lock(); a++; unlock() } }
    fun y3() { my.apply { lock() }; a++; my.apply { unlock() } }
    fun y4() { val l = my; l.lock(); a++; l.unlock(); l.withLock { a++ } }
    fun y5() { my.lock(); Thread { a++ }.start(); a++ }
    fun y6() { my.lockInterruptibly(); a++; my.unlock(); a++ }
    fun y7() { arr[0].withLock { j++ }; arr[0].lock(); j++ }
    fun y8() { arr.first().withLock { j++ }; getIt().withLock { a++ }; getIt().lock() }
    fun y9() { synchronized(my) { a++ }; my.withLock { synchronized(this) { a++ } } }
    fun z1() { my.withLock { return@withLock a++ } }
    fun z2(): Int = my.withLock { a }
    fun z3() = my.withLock<Int> { a }
    fun z4() = synchronized<Int>(my) { a }
    fun z5() = kotlin.synchronized(my) { a } + kotlin.run { a }
    fun z6() = synchronized(block = { a }, lock = my)
    fun z7() = synchronized(lock = my, block = { a })
    fun z8() = my.withLock(action = { a })
    fun z9() = my.`withLock` { a } + `synchronized`(my) { a }
    private fun getIt() = my
}
