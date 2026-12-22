package test.pkg

import androidx.annotation.GuardedBy as Gd
import com.google.errorprone.annotations.concurrent.GuardedBy as EpGuard
import java.util.concurrent.locks.ReentrantLock as RL
import kotlin.concurrent.withLock as locked
import kotlin.synchronized as sync
import test.pkg.Glob.gvar as renamed
import test.pkg.Glob.glock
import test.pkg.Glob.gfun as rfun

typealias GB = androidx.annotation.GuardedBy
typealias Lk = java.util.concurrent.locks.ReentrantLock

object Glob {
    val glock = Any()

    @field:Gd("glock")
    @JvmField
    var gvar = 0

    @Gd("glock")
    fun gfun() = 1
}

class Alias {
    private val lock = Any()
    private val re = RL()
    private val lk = Lk()

    @Gd("lock")
    private var a = 0

    @GB("lock")
    private var b = 0

    @EpGuard("re")
    private var c = 0

    @Gd("lk")
    private var d = 0

    @GB("lock")
    private fun f() = 1

    @Gd("lock")
    private fun g() = 1

    fun use() {
        a++
        b++
        c++
        d++
        f()
        g()
        renamed++
        rfun()
        sync(lock) { a++; b++; f(); g() }
        re.locked { c++ }
        lk.locked { d++ }
        sync(glock) { renamed++; rfun() }
        sync(Glob.glock) { renamed++; rfun(); Glob.gvar++; Glob.gfun() }
        synchronized(lock) { a++ }
    }
}

class OwnSync {
    private val lock = Any()

    @Gd("lock")
    private var a = 0

    private inline fun <R> synchronized(l: Any, block: () -> R): R = kotlin.synchronized(l, block)
    private fun <R> withLock(l: Any, block: () -> R): R = kotlin.synchronized(l, block)
    private fun RL.withLock(block: () -> Unit) { lock(); try { block() } finally { unlock() } }
    private val re = RL()

    @Gd("re")
    private var b = 0

    fun use() {
        synchronized(lock) { a++ }
        withLock(lock) { a++ }
        kotlin.synchronized(lock) { a++ }
        re.withLock { b++ }
        re.run { withLock { b++ } }
        re.run { locked { b++ } }
        with(re) { lock(); b++; unlock() }
        with(re) { lock(); try { b++ } finally { unlock() } }
    }
}
