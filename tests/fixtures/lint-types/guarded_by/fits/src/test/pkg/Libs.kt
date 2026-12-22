package test.pkg

import androidx.annotation.GuardedBy
import java.util.concurrent.Semaphore
import java.util.concurrent.locks.Lock
import java.util.concurrent.locks.ReentrantLock
import java.util.concurrent.locks.StampedLock
import kotlin.concurrent.withLock

typealias L = ReentrantLock
class MyLock(private val d: ReentrantLock = ReentrantLock()) : Lock by d
class SubLock : ReentrantLock()
class MySem : Semaphore(1)
interface OwnLock { fun lock(); fun unlock(); fun tryLock(): Boolean }
class OwnSem { fun acquire() {}; fun release() {} }
fun OwnLock.withLock(b: () -> Unit) { lock(); b(); unlock() }
inline fun Lock.guarded(b: () -> Unit) { lock(); try { b() } finally { unlock() } }
fun Lock.guarded2(b: () -> Unit) = withLock { b() }

class Libs(private val o: OwnLock, private val os: OwnSem) {
    private val a = L()
    private val b = MyLock()
    private val c = SubLock()
    private val d = MySem()
    private val e = StampedLock()
    private val ks = kotlinx.coroutines.sync.Semaphore(1)
    @GuardedBy("a") private var xa = 0
    @GuardedBy("b") private var xb = 0
    @GuardedBy("c") private var xc = 0
    @GuardedBy("d") private var xd = 0
    @GuardedBy("e") private var xe = 0
    @GuardedBy("o") private var xo = 0
    @GuardedBy("os") private var xs = 0
    @GuardedBy("ks") private var xk = 0
    fun f() {
        a.withLock { xa++ }; b.withLock { xb++ }; c.withLock { xc++ }
        a.guarded { xa++ }; a.guarded2 { xa++ }; a.guarded { a.withLock { xa++ } }
    }
    fun g() { a.lock(); xa++; a.unlock(); xa++ }
    fun h() { b.lock(); try { xb++ } finally { b.unlock() }; xb++ }
    fun i() { c.lockInterruptibly(); try { xc++ } finally { c.unlock() }; xc++ }
    fun j() { d.acquire(); try { xd++ } finally { d.release() }; xd++ }
    fun k() { val s = e.writeLock(); try { xe++ } finally { e.unlockWrite(s) }; e.asWriteLock().withLock { xe++ } }
    fun l() { o.lock(); try { xo++ } finally { o.unlock() }; o.withLock { xo++ }; synchronized(o) { xo++ } }
    fun m() { os.acquire(); try { xs++ } finally { os.release() }; xs++ }
    suspend fun n() { ks.acquire(); try { xk++ } finally { ks.release() } }
    fun p() { if (!a.tryLock()) return; try { xa++ } finally { a.unlock() } }
    fun q() { a.lock(); try { xa++ } finally { if (a.isHeldByCurrentThread) a.unlock() } }
    fun r() { a.lock(); try { xa++ } catch (e: Exception) { xa++; a.unlock(); throw e }; a.unlock() }
    fun s() { a.lock(); try { xa++ } finally { run { a.unlock() } } }
    fun t() { a.lock(); xa++; try { xa++ } finally { a.unlock() } }
    fun u() { a.lock(); a.apply { lock(); try { xa++ } finally { unlock() } } }
    fun v() { with(a) { lock(); try { xa++ } finally { unlock() } } }
    fun w() { a.run { withLock { xa++ } } }
    fun x() { a.newCondition().await(); xa++ }
    fun y() { val l = a; l.lock(); try { xa++ } finally { l.unlock() } }
    fun z() { val l = a; l.withLock { xa++ }; synchronized(l) { xa++ }; synchronized(a) { xa++ } }
}
