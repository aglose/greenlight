package test.pkg

import androidx.annotation.GuardedBy

actual class Actual actual constructor(actual val ctorLock: Any, private val plain: Any) {
    actual val lock = Any()
    actual var mutable: Any = Any()
    private val priv = Any()
    actual fun lockFun(): Any = lock
    external fun nativeLock(): Any
    @GuardedBy("lock") private var a = 0
    @GuardedBy("ctorLock") private var b = 0
    @GuardedBy("mutable") private var c = 0
    @GuardedBy("lockFun()") private var d = 0
    @GuardedBy("nativeLock()") private var e = 0
    @GuardedBy("getLock()") private var f = 0
    @GuardedBy("priv") private var g = 0
    @GuardedBy("this") private var h = 0
    @GuardedBy("lock") actual var i = 0
    @GuardedBy("lock") actual fun j() {}
    @GuardedBy("missing") actual fun k() {}
    actual fun use() {
        a++; b++; c++; d++; e++; f++; g++; h++; i++; j(); k()
        synchronized(lock) { a++; f++; i++; j() }
        synchronized(ctorLock) { b++ }
        synchronized(lockFun()) { d++ }
        synchronized(nativeLock()) { e++ }
        synchronized(priv) { g++ }
        synchronized(this) { h++ }
    }
}
actual val actualTop: Any = Any()
@GuardedBy("actualTop") private var actualA = 0
actual fun actualUse() { actualA++; synchronized(actualTop) { actualA++ } }
expect class Expected() { val lock: Any; fun f() }
expect val expectedTop: Any
@GuardedBy("expectedTop") private var expectedA = 0
fun expectedUse() { expectedA++; synchronized(expectedTop) { expectedA++ } }
