package test.pkg.obj

import androidx.annotation.GuardedBy

data class Da(val a: Int) {
    @GuardedBy("toString()") private val x = 1
    @GuardedBy("component1()") private val x1 = 1
    @GuardedBy("copy()") private val x2 = 1
    @GuardedBy("hashCode()") private val x3 = 1
    @GuardedBy("equals()") private val x4 = 1
    fun u() { x; x1; x2; x3; x4 }
}
class Pl {
    @GuardedBy("Da.toString()") private val x = 1
    @GuardedBy("Da.component1()") private val x1 = 1
    @GuardedBy("Da.copy()") private val x2 = 1
    @GuardedBy("Va.toString()") private val x3 = 1
    @GuardedBy("Va.hashCode()") private val x4 = 1
    @GuardedBy("toString()") private val x5 = 1
    @GuardedBy("getClass()") private val x6 = 1
    @GuardedBy("finalize()") private val x7 = 1
    @GuardedBy("En.values()") private val x8 = 1
    @GuardedBy("En.valueOf()") private val x9 = 1
    @GuardedBy("Do.toString()") private val y1 = 1
    @GuardedBy("Do.hashCode()") private val y2 = 1
    @GuardedBy("En.getName()") private val y3 = 1
    @GuardedBy("Ob.hashCode()") private val y4 = 1
    @GuardedBy("Fz.finalize()") private val y5 = 1
    @GuardedBy("Fz.toString()") private val y6 = 1
    @GuardedBy("Fz.wait()") private val y7 = 1
    @GuardedBy("Fz.getClass()") private val y8 = 1
    @GuardedBy("En.A") private val z1 = 1
    @GuardedBy("Ob.INSTANCE") private val z2 = 1
    @GuardedBy("Da.a") private val z3 = 1
    @GuardedBy("Pl.Companion") private val z4 = 1
    @GuardedBy("Companion") private val z5 = 1
    @GuardedBy("Da.getA()") private val z6 = 1
    @GuardedBy("ObjKt.tp()") private val z7 = 1
    @GuardedBy("ObjKt.top") private val z8 = 1
    fun u() { x; x1; x2; x3; x4; x5; x6; x7; x8; x9; y1; y2; y3; y4; y5; y6; y7; y8 }
    fun u2() { z1; z2; z3; z4; z5; z6; z7; z8; synchronized(En.A) { z1 }; synchronized(Ob) { z2 }; synchronized(Companion) { z4; z5 }; synchronized(Pl) { z4; z5 }; synchronized(tp()) { z7 }; synchronized(top) { z8 } }
    companion object
}
@JvmInline value class Va(val a: Int)
enum class En { A, B }
data object Do
object Ob
fun tp() = Any()
val top = Any()
interface Fz<in T> { @GuardedBy("finalize()") fun finalize(v: T?); @GuardedBy("Fz.finalize()") fun wait(a: String); @GuardedBy("itself") fun notify(a: Int); @GuardedBy("wait()") fun clone(a: Int) }
fun use(f: Fz<String>, g: Tz) { f.finalize(""); f.wait(""); f.notify(1); f.clone(1); g.finalize(1); g.toString(); g.equals(1); g.hashCode(); g.toString(1) }
class Tz { @GuardedBy("finalize()") fun finalize(a: Int) {}; @GuardedBy("toString()") override fun toString() = ""; @GuardedBy("equals()") override fun equals(o: Any?) = true; @GuardedBy("Tz.hashCode()") override fun hashCode() = 1; @GuardedBy("toString()") fun toString(a: Int) = 1 }
