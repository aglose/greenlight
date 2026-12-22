package test.pkg.casts

import androidx.annotation.GuardedBy

expect class Ex() {
    @GuardedBy("this") fun f(): Int
    @GuardedBy("nope") fun g(): Int
    @get:GuardedBy("this") val p: Int
}

expect object ExO { @GuardedBy("this") fun f(): Int }

fun useEx(e: Ex) { e.f(); e.p; ExO.f() }

external class Ext { @GuardedBy("this") fun f(): Int }
fun useExt(e: Ext) { e.f() }

class Fields {
    private val lock = Any()
    @GuardedBy("lock")
    val list: List<Int>
        field = mutableListOf()

    fun add() { list.add(1) }
    fun add2() { synchronized(lock) { list.add(1) } }

    context(c: Ctxx) fun q() = c.v
    context(Ctxx) fun q2() = v
}
class Ctxx { @GuardedBy("this") val v = 1 }

inline fun insideInline(crossinline z: () -> Unit) {
    val o = object {
        private val lock = Any()
        @GuardedBy("lock") private var c = 0
        fun g(b: () -> Unit) = b()
        fun h() { synchronized(lock) { g { c++ } } }
        fun i() { synchronized(lock) { ext { c++ } } }
    }
}
fun ext(b: () -> Unit) = b()
