// The project's own annotations with the names of the compiler's.
package taken.own

import androidx.annotation.GuardedBy

annotation class JvmStatic
annotation class JvmField
annotation class Synchronized
annotation class JvmSynthetic
annotation class JvmName(val x: String)

class O1 {
    val lock = Any()
    @JvmField @GuardedBy("lock") var a = 1
    @get:GuardedBy("lock") @JvmField val b = 1
    @Synchronized @GuardedBy("this") fun c() = 1
    @GuardedBy("lock") @JvmName("zz") fun d() = 1
    @GuardedBy("d()") @JvmSynthetic var e = 1
    @GuardedBy("this") private var g = 1
    @Synchronized fun f(o: O1) { a; b; c(); d(); e; o.a; o.b; o.d(); g }
    @kotlin.jvm.Synchronized fun k() { g }
    companion object {
        @JvmStatic @GuardedBy("this") fun s() = 1
        @JvmStatic @GuardedBy("O1.class") var t = 1
        @JvmStatic @GuardedBy("O1.class") fun u() = 1
        fun f() { s(); t; u(); synchronized(O1::class.java) { t; u() } }
    }
}
fun u(o: O1) { o.a; o.b; o.d(); O1.s(); O1.t; O1.u() }
