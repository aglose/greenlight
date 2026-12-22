package test.pkg

import androidx.annotation.GuardedBy

class Internals {
    internal val lock = Any()
    internal var varLock = Any()
    internal fun lockMethod() = lock
    @GuardedBy("getLock()") private var a = 0
    @GuardedBy("Internals.getLock()") private var b = 0
    @GuardedBy("lockMethod()") private var c = 0
    @GuardedBy("setVarLock()") private var d = 0
    @GuardedBy("lock") internal var e = 0
    @GuardedBy("lock") internal fun f() {}
    fun use() { a++; b++; c++; d++; e++; f(); synchronized(lock) { a++; b++; e++; f() } }
    val g: Internals get() = this
}
fun other(i: Internals) { i.e++; i.f(); synchronized(i.lock) { i.e++; i.f(); i.g.e++ } }
