// Which of several functions a call means, and which receivers a nested class has.
package taken.overloads

import androidx.annotation.GuardedBy

open class A
open class Base {
    @GuardedBy("Base.class") open fun f(a: Any) = 1
    @GuardedBy("Base.class") open fun h(i: Int, j: Int = 1) = 1
}
open class K : Base() {
    @GuardedBy("K.class") fun f(vararg a: Any) = 1
    @GuardedBy("K.class") fun h(i: Int) = 1
    @GuardedBy("K.class") fun only(vararg a: Any) = 1

    fun calls(o: K, a: Any) {
        f(a)
        f(a, a)
        f()
        this.f(A())
        o.f(o)
        with(o) { f(this) }
        h(1)
        h(1, 2)
        only(a)
        only()
    }

    // An extension of the superclass applies to `this`; a nested class has no `this` of `K`.
    fun here() { ext; fext() }
    companion object {
        private val ext: A get() = A()
        fun there() { ext }
    }
    class Nested { fun f() { ext.toString() } }
    inner class Inner { fun f() { ext.toString() } }
}
@get:GuardedBy("A.class") val Base.ext: Int get() = 1
@GuardedBy("A.class") fun Base.fext() = 1

class M {
    @GuardedBy("M.class") fun A.g(r: Runnable) = 1
    @GuardedBy("M.class") fun plain() = 1
    fun refs(o: M) { o::plain; this::plain }
}
val M.g: Int get() = 1
@GuardedBy("M.class") fun M.top() = 1
fun references(o: M, l: List<M>) {
    o::g
    l[0]::g
    o::top
}
