package test.pkg.shown

import androidx.annotation.GuardedBy

open class Base {
    @GuardedBy("this") protected fun step() {}
    @GuardedBy("this") private fun mine() {}
    @GuardedBy("this") protected var level = 0
    protected val next: Item get() = Item()
    val item: Item get() = Item()
    companion object {
        val shared: Item get() = Item()
        fun make() = Item()
        protected val kept: Item get() = Item()
    }
}
open class Derived : Base()
class Item { @GuardedBy("this") fun use() {}; @GuardedBy("this") val size = 0; val derived = Derived() }
class Plain { fun use() {}; val size = 0; fun step() {} }

val shared = Plain()
fun make() = Plain()
val Base.next: Plain get() = Plain()
fun Base.mine() {}
val kept = Plain()

// What a class sees of a superclass, and of a value that is not of the class itself.
class Sees(val plain: Plain) : Derived() {

    fun a(b: Base, d: Derived, s: Sees) {
        step(); b.step(); d.step(); s.step()
        next.use(); b.next.use(); d.next.use(); s.next.use()
        shared.use(); shared.size; make().use(); kept.use()
        b.item.use(); s.item.size
        b.apply { step(); next.use(); level = 1; item.use() }
        s.apply { step(); next.use(); level = 1; item.use() }
        with(d) { mine(); step(); level++ }
    }
    fun Base.ext() { step(); next.use(); level = 2 }
    fun Sees.ext2() { step(); next.use(); level = 2; mine() }
    inner class In : Base() { fun b() { step(); level++; next.use(); this@Sees.step(); this@Sees.level++ } }
    companion object { fun c(s: Sees, b: Base) { s.step(); b.step(); s.level = 1; s.next.use() } }
    class Nested { fun d(s: Sees, d: Derived) { s.step(); s.apply { step() }; d.step(); shared.use(); make().use() } }
}
class Outside(val b: Base) {
    fun step() {}
    fun e() { b.step(); b.next.use(); b.apply { step(); next.use() }; with(b) { mine() }; shared.use(); kept.use() }
}
class Twice {
    private val lock = Any()
    @GuardedBy("itself") var key: Any = Any()
        get() = field
        set(v) { field = v }
    @GuardedBy("lock") var other = 0
        get() = field + 1
        set(v) { field = v }
    @GuardedBy("lock") private var hidden = 0
        get() = field + 1
    @GuardedBy("Companion") var named = 0
    fun f() { key; other; hidden; named; synchronized(key) { key }; synchronized(lock) { other; hidden } }
    companion object {
        var key: Any = Any()
        private val other = 1
        val hidden = 2
        const val lock2 = 3
        fun g(t: Twice) { t.key; t.other; other; hidden; key; t.hidden }
    }
}
class CompanionName {
    @GuardedBy("this") var Companion = 0
        get() = field
    @GuardedBy("this") private var k = 0
        get() = field
    fun f() { Companion; k }
    companion object { fun g() = 1 }
}
object WithInstance {
    @GuardedBy("this") var INSTANCE: Any = 1
        get() = field
    @GuardedBy("INSTANCE") private var x = 0
    fun f() { INSTANCE; x; synchronized(INSTANCE) { x }; synchronized(WithInstance) { x; INSTANCE } }
}
class Fixed {
    companion object Lock
    @GuardedBy("Lock") private var a = 0
    private val Lock = Any()
    fun f() { a; synchronized(Lock) { a }; synchronized(Fixed) { a }; synchronized(Fixed.Lock) { a } }
}
