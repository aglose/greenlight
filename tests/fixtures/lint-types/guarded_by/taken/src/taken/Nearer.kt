// Overloads a superclass has: the nearer one is called, not the class's own.
package taken.nearer

import androidx.annotation.GuardedBy

open class A
open class B : A()
class C : B()
open class P {
    @GuardedBy("P.class") open fun n(i: Int) = 1
    @GuardedBy("P.class") open fun s(s: String) = 1
    @GuardedBy("P.class") open fun c(b: B) = 1
    @GuardedBy("P.class") open fun g(l: List<Int>) = 1
    @GuardedBy("P.class") open fun l(b: () -> Int) = 1
    @GuardedBy("P.class") open fun d(i: Int) = 1
    @GuardedBy("P.class") open fun two(i: Int, a: Any) = 1
    @GuardedBy("P.class") open fun prim(i: Int) = 1
}
open class Q : P() {
    @GuardedBy("Q.class") fun n(i: Int?) = 1
    @GuardedBy("Q.class") fun s(s: Any) = 1
    @GuardedBy("Q.class") fun c(b: A) = 1
    @GuardedBy("Q.class") fun g(l: Collection<Int>) = 1
    @GuardedBy("Q.class") fun l(b: Any) = 1
    @GuardedBy("Q.class") fun d(i: Int, j: Int = 1) = 1
    @GuardedBy("Q.class") fun two(i: Int?, a: Any) = 1
    @GuardedBy("Q.class") fun <T> prim(i: T) = 1
    fun f(i: Int, ni: Int?, st: String, b: B, bn: B?) {
        n(1); n(i); n(ni); n(null); this.n(1); if (ni != null) n(ni); n(i = 1)
        s(""); s(st); s(1); s("$i")
        c(B()); c(C()); c(A()); c(b); if (bn != null) c(bn)
        g(listOf(1)); g(setOf(1))
        l { 1 }; l({ 1 }); l(1)
        d(1); d(1, 2)
        two(1, 1); two(ni, 1); two(1, "")
        prim(1); prim(""); prim(ni)
    }
}
fun f(q: Q, p: P, i: Int, ni: Int?) {
    q.n(1); q.n(ni); p.n(1); q.s(""); q.s(1); q.c(B()); q.c(A()); q.g(listOf(1)); q.d(1); q.two(1, 1); q.prim(1); q.apply { n(1); s(""); n(ni) }
}
@GuardedBy("P.class") fun P.ext(i: Int) = 1
@GuardedBy("Q.class") fun P.ext(i: Int?) = 1
@GuardedBy("P.class") fun Q.on(i: Int?) = 1
@GuardedBy("Q.class") fun P.on(i: Int) = 1
@GuardedBy("P.class") fun top(i: Int) = 1
@GuardedBy("Q.class") fun top(i: Int?) = 1
@JvmName("rn2") @GuardedBy("P.class") fun P?.rn() = 1
@GuardedBy("Q.class") fun P.rn() = 1
fun g(q: Q, p: P, ni: Int?) { p.ext(1); p.ext(ni); p.on(1); top(1); top(ni); p.rn(); q.rn() }
