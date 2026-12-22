package test.pkg.stat

import androidx.annotation.GuardedBy

class Wq {
    class State
    class Builder private constructor() {
        @field:GuardedBy("Builder.from()") private val a = 1
        @GuardedBy("Builder.plain()") private val b = 1
        @GuardedBy("from()") private val c = 1
        @GuardedBy("Builder.one()") private val d = 1
        @GuardedBy("Builder.two()") private val e = 1
        @GuardedBy("one()") private val e2 = 1
        @GuardedBy("Companion.one()") private val e3 = 1
        @GuardedBy("Builder.one()") fun f() = 1
        @GuardedBy("Builder.nope()") fun f2() = 1
        @GuardedBy("Builder.lk") fun f3() = 1
        @GuardedBy("Builder.lk2") fun f4() = 1
        @GuardedBy("Builder.getLk()") fun f5() = 1
        @GuardedBy("Builder.getLk2()") fun f6() = 1
        @GuardedBy("Builder.INST") fun f7() = 1
        @GuardedBy("Wq.Builder.one()") fun f8() = 1
        fun use() { a; b; c; d; e; e2; e3; f(); f3(); f4(); f5(); f6(); f7(); f8() }
        companion object {
            @JvmStatic fun from(s: List<State>): Builder = Builder()
            fun plain() = 1
            @JvmStatic fun one() = Any()
            @JvmStatic fun two(a: Int) = Any()
            @JvmStatic val lk = Any()
            val lk2 = Any()
            @JvmField val INST = Any()
        }
    }
}
class Top {
    @GuardedBy("Top.one()") private val d = 1
    @GuardedBy("Top.from()") private val e = 1
    @GuardedBy("Ob.one()") private val f = 1
    @GuardedBy("Ob.two()") private val g = 1
    fun use() { d; e; f; g }
    companion object { @JvmStatic fun one() = Any(); @JvmStatic fun from(s: List<Any>): Top = Top() }
}
object Ob { @JvmStatic fun one() = Any(); fun two() = Any() }
interface Df { @GuardedBy("this") fun a(x: Int = 1, y: Int = 2); fun b(x: Int = 1) ; @GuardedBy("this") fun c(x: Int = 1) }
open class Di : Df { @GuardedBy("Di.class") override fun a(x: Int, y: Int) {}; @GuardedBy("this") override fun b(x: Int) {}; override fun c(x: Int) {}; fun u() { a(); a(1); a(y = 1); a(1, 2); b(); c(); c(1); this.c() } }
class Dj : Di() { fun u2(d: Df, i: Di, j: Dj) { a(); b(); c(); d.a(); d.b(); d.c(); i.a(); i.b(); i.c(); j.a(); j.b(); j.c(); with(i) { c(); a() }; d.run { a(); c() }; super.a() } }
