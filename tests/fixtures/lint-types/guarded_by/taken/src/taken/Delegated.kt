// Guards that name a method the class has by delegation: lint finds it twice.
package taken.delegated

import androidx.annotation.GuardedBy

interface I { fun mon(): Any; val monP: Any; fun two(): Any }
class Impl : I { override fun mon() = Any(); override val monP = Any(); override fun two() = Any() }

class D1(d: I) : I by d {
    @GuardedBy("mon()") var a = 1
    @GuardedBy("getMonP()") var b = 1
    @GuardedBy("monP") var c = 1
    @GuardedBy("two()") var e = 1
    override fun two() = Any()
    fun f() { a; b; c; e; synchronized(mon()) { a }; synchronized(monP) { b; c }; synchronized(two()) { e } }
}
class D2(private val d: I) : I by d {
    @GuardedBy("mon()") private var a = 1
    @GuardedBy("D2.mon()") private var b = 1
    @GuardedBy("D2.this.mon()") private var c = 1
    @GuardedBy("mon()") fun g() = 1
    fun f() { a; b; c; g(); synchronized(this.mon()) { a; b; c; g() } }
}
object D3 : I by Impl() {
    @GuardedBy("mon()") private var a = 1
    fun f() { a; synchronized(mon()) { a } }
}
class D4(l: MutableList<Int>) : MutableList<Int> by l {
    @GuardedBy("this") private var a = 1
    @GuardedBy("iterator()") private var b = 1
    fun f() { a; b; synchronized(this) { a } }
}
interface J { @GuardedBy("this") fun g() = 1; @get:GuardedBy("this") val p: Int }
class JI : J { override val p = 1 }
class D5(j: J) : J by j { fun f() { g(); p; this.g(); synchronized(this) { g(); p } }; inner class N { fun f() { g(); p; this@D5.g() } } }
fun u(d: D5, j: J) { d.g(); d.p; j.g(); j.p; synchronized(d) { d.g(); d.p } }
