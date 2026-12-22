package test.pkg.exp

import androidx.annotation.GuardedBy

actual class Two {
    @GuardedBy("this") private var a = 1
        get() = field
        set(v) { field = v }
    @GuardedBy("this") fun f() {}
    @GuardedBy("this") private fun g(i: Int) = 1
    actual fun lock() { a; a = 2; f(); listOf(1).map(::g) }
    inner class In { @GuardedBy("this") private val i = 1; fun u() { i; f() } }
    companion object { @GuardedBy("this") private val c = 1; fun u() { c } }
}
@GuardedBy("this") actual fun top() {}
@GuardedBy("this") actual fun top2() {}
@get:GuardedBy("this") actual val tv: Int get() = 1
class Us { fun u(t: Two) { top(); top2(); tv; t.f(); val o = object { @GuardedBy("this") private val z = 1; fun q() { z } } } }
class Sub { @GuardedBy("this") private val z = Two(); fun q() { z.f(); z } }
