package test.pkg

import androidx.annotation.GuardedBy
import java.util.concurrent.locks.ReentrantReadWriteLock
import java.util.concurrent.locks.ReadWriteLock
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

open class Base {
    @Synchronized fun viaBase() {
        if (this is Sub) { x = 1; println(x) }
        (this as? Sub)?.x = 2
    }
    fun blockBase() {
        synchronized(this) { if (this is Sub) x = 1 }
        if (this is Sub) synchronized(this) { x = 1 }
    }
}

class Sub : Base() {
    @GuardedBy("this") var x = 0
    @GuardedBy("this") fun g() {}
}

fun Base.ext() {
    synchronized(this) { if (this is Sub) { x = 1; g() } }
    if (this is Sub) { synchronized(this) { x = 1; g() } }
}

@Synchronized fun top() {}

class MyRw : ReentrantReadWriteLock() {
    @GuardedBy("this") private var count = 0
    @GuardedBy("MyRw.class") private var count2 = 0
    @GuardedBy("itself") private var count3 = 0
    fun inc() { count++; count2++; count3++; synchronized(this) { count++; count2++ } }
    @GuardedBy("this") private fun f() {}
    fun callsF() = f()
}

class Holder<L : ReadWriteLock, M : ReentrantLock>(private val lock: L, private val m: M) {
    @GuardedBy("lock") private var x = 0
    @GuardedBy("m") private var y = 0
    fun f() { x++; y++; m.withLock { y++ } }
}

class HolderN<L>(private val lock: L) where L : ReadWriteLock, L : java.io.Serializable {
    @GuardedBy("lock") private var x = 0
    fun f() { x++ }
}

object RwObject : ReentrantReadWriteLock() {
    @GuardedBy("this") private var a = 0
    @GuardedBy("INSTANCE") private var b = 0
    @GuardedBy("RwObject.INSTANCE") private var c = 0
    fun f() { a++; b++; c++ }
}

class WithRwCompanion {
    @GuardedBy("Companion") private var a = 0
    fun f() { a++ }
    companion object : ReentrantReadWriteLock()
}
class ItselfRw {
    @GuardedBy("itself") private val rw = ReentrantReadWriteLock()
    fun f() { rw.readLock().lock() }
}
