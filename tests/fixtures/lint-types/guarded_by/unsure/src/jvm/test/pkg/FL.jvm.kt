package test.pkg.fl

import androidx.annotation.GuardedBy

internal actual class FileLock actual constructor(filename: String) {
    @GuardedBy("this") private val a = "$filename.lck"
    @GuardedBy("this") private fun f() {}
    @get:GuardedBy("this") val c get() = 1
    actual fun lock() { a; f(); c }
    fun other() { a; f(); c }
}
actual class Two {
    @GuardedBy("this") private val a = 1
    @GuardedBy("this") fun f() {}
    @GuardedBy("this") val b = 1
    actual fun lock() { a; f(); b }
    fun other() { a; f(); b }
    class Nest { @GuardedBy("this") private val a = 1; fun other() { a } }
}
actual class NoExpect {
    @GuardedBy("this") private val a = 1
    @GuardedBy("this") fun f() {}
    @GuardedBy("this") val b = 1
    actual fun lock() { a; f(); b }
    fun other() { a; f(); b }
}
class Plain { @GuardedBy("this") private val a = 1; fun use(t: Two) { a; t.f(); t.b } }
actual fun top() { Plain().use(Two()) }
actual val prop: Int = 1
@GuardedBy("this") private var z = 1
fun useZ() { z }
