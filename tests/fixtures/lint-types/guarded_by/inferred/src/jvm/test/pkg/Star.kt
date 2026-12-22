package test.pkg.star

import androidx.annotation.*
import test.pkg.*
import java.util.concurrent.locks.*
import kotlin.concurrent.*

annotation class Synchronized
class ReentrantLock { fun lock() {}; fun unlock() {} }
inline fun <T> ReentrantLock.withLock(b: () -> T) = b()
class S {
    private val lock = ReentrantLock()
    private val real = java.util.concurrent.locks.ReentrantLock()
    @GuardedBy("lock") private var a = 0
    @GuardedBy("real") private var b = 0
    @GuardedBy("this") private var c = 0
    @Synchronized fun f() { a; b; c; lock.withLock { a }; real.withLock { b }; synchronized(this) { c }; synchronized("") { c }; lock.lock(); a; lock.unlock(); a }
    @kotlin.jvm.Synchronized fun g() { a; b; c }
    fun h(lock: Any, real: java.util.concurrent.locks.ReentrantLock) { synchronized(lock) { a }; real.withLock { b }; this.real.withLock { b }; synchronized(this.lock) { a } }
}
class T { annotation class GuardedBy(val v: String); @GuardedBy("no") private var x = 1; @androidx.annotation.GuardedBy("no") private var y = 1; fun f() { x; y } }
