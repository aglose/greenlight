// Objects in the arguments of a supertype's constructor: outside of an object literal, inside of a class.
package taken.args

import androidx.annotation.GuardedBy

interface I { fun i() = 1 }
open class P(val p: Any?) { @JvmField protected var bf = 1; @JvmField val fin = 1; fun pm() = 1 }

class Top {
    @JvmField var tv = 1
    private val tf = Any()

    // Another object in the arguments of the constructor of the object's class.
    val o1 = object : P(object : I {
        @GuardedBy("bf") override fun i() = 1
        @GuardedBy("fin") fun a() = 1
        @GuardedBy("mine") fun b() = 1
        @GuardedBy("tv") fun c() = 1
        @GuardedBy("tf") fun d() = 1
        @GuardedBy("pm()") fun e() = 1
        @GuardedBy("P.this") fun f() = 1
        @GuardedBy("Top.this") fun g() = 1
        fun u() { i(); a(); b(); c(); d(); e(); f(); g() }
    }) {
        private var mine = 1
        @GuardedBy("bf") fun z() = 1
        fun y() { z() }
    }
    val o2 = object : P(run { object : I { @GuardedBy("bf") override fun i() = 1; @GuardedBy("tf") fun d() = 1; fun u() { i(); d() } } }) {}
    val o3 = object : I by object : I { @GuardedBy("tf") override fun i() = 1; @GuardedBy("om") fun d() = 1; fun u() { i(); d() } } { private var om = 1 }
}

class Named : P(object : I { @GuardedBy("bf") override fun i() = 1; @GuardedBy("own") fun a() = 1; fun u() { i(); a() } }) { private var own = 1; private val ofin = 1
    @GuardedBy("bf") fun z() = 1
    fun y() { z() } }
class Sec : P { constructor() : super(object : I { @GuardedBy("bf") override fun i() = 1; @GuardedBy("own") fun a() = 1; fun u() { i(); a() } }) ; private var own = 1 }
class Dfl(val q: Any = object : I { @GuardedBy("own") override fun i() = 1; @GuardedBy("ofin") fun a() = 1; fun u() { i(); a() } }) { private var own = 1; private val ofin = 1 }
class Dele : I by object : I { @GuardedBy("own") override fun i() = 1; @GuardedBy("ofin") fun a() = 1; fun u() { i(); a() } } { private var own = 1; private val ofin = 1 }
class Fn { private var own = 1; private val ofin = 1
    fun f(q: Any = object : I { @GuardedBy("own") override fun i() = 1; @GuardedBy("ofin") fun a() = 1; fun u() { i(); a() } }) {}
    init { object : I { @GuardedBy("own") override fun i() = 1; @GuardedBy("ofin") fun a() = 1; fun u() { i(); a() } } } }
enum class En(val q: Any) { A(object : I { @GuardedBy("own") override fun i() = 1; @GuardedBy("ofin") fun a() = 1; fun u() { i(); a() } }) { private var inA = 1; fun g() = 1 },
    B(object : I { @GuardedBy("inB") override fun i() = 1; fun u() { i() } }) { private var inB = 1 };
    private var own = 1; private val ofin = 1 }
class Lm : P({ object : I { @GuardedBy("own") override fun i() = 1; fun u() { i() } } }) { private var own = 1 }
class Loc : P(run { class L { @GuardedBy("own") fun i() = 1; fun u() { i() } }; L() }) { private var own = 1 }
