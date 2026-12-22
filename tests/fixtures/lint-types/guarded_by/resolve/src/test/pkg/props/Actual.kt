package test.pkg.props

import androidx.annotation.GuardedBy

actual class Act {
    private val lock = Any()
    @GuardedBy("lock") private var a = 0
    @GuardedBy("lock") private fun f() = 1
    @GuardedBy("nolock") private fun f2() = 1
    actual fun b() = a + f()
    @GuardedBy("lock") actual fun c() = 1
    @GuardedBy("lock") actual var d = 0
    @GuardedBy("lock") var e = 0
    fun x() { c(); d; e; synchronized(lock) { c(); d; e } }
}

expect class Both { fun b(): Int; @GuardedBy("this") fun c(): Int }
actual class Both {
    @GuardedBy("this") private var a = 0
    actual fun b() = a
    actual fun c() = 1
}
fun useBoth(b: Both, a: Act) { b.b(); b.c(); a.c(); a.d; a.e }
expect fun plat(): Int
@GuardedBy("Both.class") actual fun plat() = 1
fun usePlat() = plat()
