package test.pkg

import androidx.annotation.GuardedBy
import java.util.concurrent.Semaphore
import java.util.concurrent.locks.Lock
import java.util.concurrent.locks.ReentrantLock
import java.util.concurrent.locks.ReentrantReadWriteLock
import kotlin.concurrent.read
import kotlin.concurrent.withLock
import kotlin.concurrent.write
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

class Locks(private val ctorLock: Lock) {
    private val lock = ReentrantLock()
    private val other = ReentrantLock()
    private val semaphore = Semaphore(1)
    private val rw = ReentrantReadWriteLock()
    private val mutex = Mutex()
    private var varLock: Lock = ReentrantLock()
    private val nullable: Lock? = null
    private val typed: Lock = lock

    @GuardedBy("lock") private var x = 0
    @GuardedBy("semaphore") private var s = 0
    @GuardedBy("rw") private var r = 0
    @GuardedBy("mutex") private var m = 0
    @GuardedBy("varLock") private var v = 0
    @GuardedBy("ctorLock") private var c = 0
    @GuardedBy("nullable") private var n = 0

    fun plainLock() {
        lock.lock()
        x++
        lock.unlock()
        x++
    }

    fun twice() {
        lock.lock()
        x++
        x++
        lock.unlock()
    }

    fun tryFinally() {
        lock.lock()
        try {
            x++
        } finally {
            lock.unlock()
        }
        x++
    }

    fun lockInTry() {
        try {
            lock.lock()
            x++
        } finally {
            lock.unlock()
        }
    }

    fun otherLock() {
        other.lock()
        try {
            x++
        } finally {
            other.unlock()
        }
    }

    fun useInFinally() {
        lock.lock()
        try {
            x++
        } catch (e: Exception) {
            x++
        } finally {
            x++
            lock.unlock()
            x++
        }
    }

    fun tryLock() {
        if (lock.tryLock()) {
            try {
                x++
            } finally {
                lock.unlock()
            }
        }
        x++
    }

    fun tryLockElse() {
        if (!lock.tryLock()) {
            x++
            return
        }
        x++
    }

    fun interruptibly() {
        lock.lockInterruptibly()
        try {
            x++
        } finally {
            lock.unlock()
        }
    }

    fun semaphores() {
        semaphore.acquire()
        try {
            s++
        } finally {
            semaphore.release()
        }
        semaphore.acquireUninterruptibly()
        s++
        semaphore.release()
        s++
        semaphore.tryAcquire()
        s++
    }

    fun withLocks() {
        lock.withLock { x++ }
        lock.withLock(action = { x++ })
        this.lock.withLock { x++ }
        this@Locks.lock.withLock { x++ }
        other.withLock { x++ }
        other.withLock { lock.withLock { x++ } }
        lock.withLock { other.withLock { x++ } }
        nullable?.withLock { n++ }
        ctorLock.withLock { c++ }
        this.ctorLock.withLock { c++ }
        varLock.withLock { v++ }
        val y = lock.withLock { x }
        lock.withLock { { x++ } }
        lock.withLock {
            listOf(1).forEach { x += it }
            listOf(1).map { x + it }
            Runnable { x++ }
        }
    }

    suspend fun mutexes() {
        mutex.withLock { m++ }
        m++
        lock.withLock { m++ }
    }

    fun readWrite() {
        r++
        rw.read { r++ }
        rw.write { r++ }
        rw.readLock().lock()
        r++
    }

    fun readLock() {
        rw.readLock().lock()
        try {
            x++
        } finally {
            rw.readLock().unlock()
        }
        rw.readLock().withLock { x++ }
    }

    fun aliases() {
        val l = lock
        l.lock()
        try {
            x++
        } finally {
            l.unlock()
        }
        l.withLock { x++ }
        with(lock) {
            lock()
            x++
            unlock()
        }
        lock.apply { lock() }
        x++
    }

    fun nested(o: Locks) {
        o.lock.lock()
        try {
            o.x++
            x++
        } finally {
            o.lock.unlock()
        }
        o.lock.withLock { o.x++; x++ }
        lock.withLock { o.x++; x++ }
        nullable?.lock()
        n++
        nullable!!.lock()
        n++
    }

    fun loops() {
        for (i in 0..3) {
            lock.lock()
        }
        x++
        while (lock.isLocked) lock.unlock()
        x++
    }

    fun returns(b: Boolean) {
        if (b) {
            lock.lock()
        }
        x++
    }

    fun nestedTry() {
        lock.lock()
        try {
            try {
                x++
            } finally {
                other.unlock()
            }
            x++
        } finally {
            lock.unlock()
        }
    }

    fun unlockInLambda() {
        lock.lock()
        try {
            x++
        } finally {
            run { lock.unlock() }
        }
        x++
    }

    @GuardedBy("lock")
    fun releases() {
        try {
            x++
        } finally {
            lock.unlock()
        }
        x++
    }

    @GuardedBy("lock")
    fun held() {
        x++
    }

    fun callsHeld() {
        held()
        lock.withLock { held() }
        lock.lock()
        held()
        lock.unlock()
    }
}

class MyLock : ReentrantLock()

class UsesMyLock {
    private val lock = MyLock()
    @GuardedBy("lock") private var x = 0

    fun f() {
        lock.withLock { x++ }
        lock.lock()
        try {
            x++
        } finally {
            lock.unlock()
        }
    }
}

class NotALock {
    fun lock() {}
    fun unlock() {}
    fun tryLock() = true
}

class UsesNotALock {
    private val lock = NotALock()
    @GuardedBy("lock") private var x = 0

    fun f() {
        lock.lock()
        x++
        lock.unlock()
        synchronized(lock) { x++ }
    }
}
