package test.pkg.rel

import androidx.annotation.GuardedBy

open class Parent {
    @GuardedBy("this") private var own = 0
    @Synchronized fun f(c: Child) {
        with(c) { g(); p; p = 2 }
        c.apply { g(); h() }
        c.run { g(); p = 1 }
        c.g()
        own++
        c.also { g2() }
        c.own++
    }
    @GuardedBy("this") fun g2() {}
    fun block(c: Child) {
        synchronized(this) { with(c) { g(); p; p = 2 }; c.g() }
        synchronized(c) { with(c) { g() }; c.g(); g2(); with(this) { g2() } }
    }
    @Synchronized fun literal() = object : Child() {
        fun m() { g(); p = 1; println(p) }
    }
    fun literal2() { synchronized(this) { object : Child() { fun m() { g(); p = 1 } } } }
}

open class Child : Parent() {
    @get:GuardedBy("this") @set:GuardedBy("this") var p = 0
    @GuardedBy("this") fun g() {}
    @GuardedBy("Child.class") fun h() {}
    @GuardedBy("Parent.class") fun h2() {}
    @GuardedBy("Child.this") fun h3() {}
    fun k(o: Other) { synchronized(Parent::class.java) { h(); h2() }; synchronized(Other::class.java) { h() } }
    fun l(o: Other) { with(o) { synchronized(this) { g(); h3() }; synchronized(this@Child) { g(); h3() } } }
}
class Other
fun Parent.outside(c: Child) {
    synchronized(this) { with(c) { g() }; c.g() }
    synchronized(this) { if (this is Child) { g(); h3(); p++ } }
    if (this is Child) synchronized(this) { g(); h3(); p++ }
    this as Child
    synchronized(this) { g(); h3(); p++ }
    g()
}
