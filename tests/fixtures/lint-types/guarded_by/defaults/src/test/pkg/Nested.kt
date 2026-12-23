package test.pkg.nest

import androidx.annotation.GuardedBy

open class Sup { companion object { @JvmStatic fun sst() = Any(); fun ssp() = Any() }; fun sm() = Any() }
class Out {
    inner class In : Sup() {
        @GuardedBy("Out.one()") private val a = 1
        @GuardedBy("Out.two()") private val b = 1
        @GuardedBy("In.sst()") private val c = 1
        @GuardedBy("In.ssp()") private val d = 1
        @GuardedBy("In.sm()") private val e = 1
        @GuardedBy("Sup.sst()") private val f = 1
        fun u() { a; b; c; d; e; f }
    }
    class Nst {
        @GuardedBy("Nst.one()") var p = 1
        @GuardedBy("Nst.two()") var q = 1
            @GuardedBy("Nst.two()") get
        @GuardedBy("Out.one()") var r = 1
        @GuardedBy("Nst.Companion.one()") var s = 1
        @GuardedBy("Nst.this.one()") var t = 1
        @GuardedBy("Nst.one()") @Synchronized fun m1() { p; q; r }
        @GuardedBy("Nst.two()") fun m2() { p; q; r; s; t; synchronized(one()) { p }; synchronized(two()) { q }; m1() }
        inner class Dp { @GuardedBy("Nst.one()") val x = 1; @GuardedBy("Nst.two()") val y = 1; @GuardedBy("Dp.dd()") val z = 1; fun u() { x; y; z } ; fun dd() = Any() }
        companion object {
            @JvmStatic fun one() = Any(); fun two() = Any()
            @GuardedBy("Nst.one()") private var ca = 1
            @GuardedBy("Nst.two()") private var cb = 1
            @GuardedBy("Companion.two()") private var cc = 1
            @GuardedBy("Nst.one()") fun cd() {}
            @GuardedBy("Companion.one()") fun ce() {}
            @GuardedBy("Nst.two()") @JvmStatic fun cf() {}
            fun cu() { ca; cb; cc; cd(); ce(); cf() }
        }
    }
    companion object { @JvmStatic fun one() = Any(); fun two() = Any() }
    object Obj { @GuardedBy("Obj.o1()") private val a = 1; @GuardedBy("Obj.o2()") private val b = 1; @JvmStatic fun o1() = Any(); fun o2() = Any(); fun u() { a; b } }
}
class Nst { fun one() = Any(); fun other() = Any() }
fun x() { val l = object : Sup() { @GuardedBy("sst()") private val a = 1; @GuardedBy("sm()") private val b = 1; fun u() { a; b } } }
