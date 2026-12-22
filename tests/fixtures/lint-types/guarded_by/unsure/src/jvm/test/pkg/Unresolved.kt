package test.pkg.unk

import androidx.annotation.GuardedBy
import missing.lib.Stmt
import missing.lib.Base

typealias Al2 = Stmt
interface Raw<X> {
    fun o1(s: Stmt<Int>); fun o2(s: Stmt?); fun o3(s: Array<Stmt>); fun o4(vararg s: Stmt); fun o5(s: Stmt.Inner); fun o6(s: Al2); fun o7(s: List<Al2>)
    fun Stmt.o8(); fun List<Stmt>.o9(); fun p1(s: X); fun p2(s: List<X>); fun p3(s: Int, t: Stmt); fun p4(s: Stmt.() -> Unit); fun <T : Stmt> p5(t: T); fun <T> p6(t: T); val p7: List<Stmt>; fun p8(): List<Stmt>
    val List<Stmt>.p9: Int
}
abstract class P : Raw<Stmt> {
    @GuardedBy("this") override fun o1(s: Stmt<Int>) {}
    @GuardedBy("this") override fun o2(s: Stmt?) {}
    @GuardedBy("this") override fun o3(s: Array<Stmt>) {}
    @GuardedBy("this") override fun o4(vararg s: Stmt) {}
    @GuardedBy("this") override fun o5(s: Stmt.Inner) {}
    @GuardedBy("this") override fun o6(s: Al2) {}
    @GuardedBy("this") override fun o7(s: List<Al2>) {}
    @GuardedBy("this") override fun Stmt.o8() {}
    @GuardedBy("this") override fun List<Stmt>.o9() {}
    @GuardedBy("this") override fun p1(s: Stmt) {}
    @GuardedBy("this") override fun p2(s: List<Stmt>) {}
    @GuardedBy("this") override fun p3(s: Int, t: Stmt) {}
    @GuardedBy("this") override fun p4(s: Stmt.() -> Unit) {}
    @GuardedBy("this") override fun <T : Stmt> p5(t: T) {}
    @GuardedBy("this") override fun <T> p6(t: T) {}
    @get:GuardedBy("this") override val p7: List<Stmt> get() = TODO()
    @GuardedBy("this") override fun p8(): List<Stmt> = TODO()
    @get:GuardedBy("this") override val List<Stmt>.p9: Int get() = 1
    fun use(s: Stmt, l: List<Stmt>, a: Array<Stmt>, i: Stmt.Inner, si: Stmt<Int>) {
        o1(si)
        o2(s)
        o3(a)
        o4(s)
        o5(i)
        o6(s)
        o7(l)
        s.o8()
        l.o9()
        p1(s)
        p2(l)
        p3(1, s)
        p4 { }
        p5(s)
        p6(1)
        p7
        p8()
        l.p9
        listOf(l).forEach(::o7)
        listOf(s).forEach(::o2)
    }
}
class Q : Base() {
    @GuardedBy("this") override fun o1(s: Stmt) {}
    @GuardedBy("this") override fun o2(s: List<Stmt>) {}
    @GuardedBy("this") override fun o3(s: Int) {}
    @GuardedBy("this") override fun equals(o: Any?) = true
    fun use(s: Stmt, l: List<Stmt>) { o1(s); o2(l); o3(1); equals(1); this.o2(l) }
}
class Q2(val p: P) { fun u(l: List<Stmt>) { p.o7(l); p.o6(TODO()); p.p8() } }
interface R1 { @GuardedBy("this") fun a(l: List<Stmt>) {} }
class R2 : R1 { override fun a(l: List<Stmt>) {}; fun u(l: List<Stmt>) { a(l) } }
class R3 : R1 { fun u(l: List<Stmt>) { a(l) } }
