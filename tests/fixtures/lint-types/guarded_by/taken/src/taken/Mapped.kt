// Locks on a receiver whose Java and Kotlin classes are one.
package taken.mapped

import androidx.annotation.GuardedBy

class L1 : AbstractList<Int>() {
    override val size = 1
    override fun get(index: Int) = 1
    @GuardedBy("this") private var a = 1
    fun f(m: MutableList<Int>, r: List<Int>, c: MutableCollection<Int>, i: MutableIterable<Int>) {
        m.apply { synchronized(this) { a } }
        r.apply { synchronized(this) { a } }
        c.apply { synchronized(this) { a } }
        i.apply { synchronized(this) { a } }
    }
    @Suppress("PLATFORM_CLASS_MAPPED_TO_KOTLIN")
    fun g(m: java.util.List<Int>, r: java.util.Collection<Int>, c: java.lang.Iterable<Int>) {
        m.apply { synchronized(this) { a } }
        r.apply { synchronized(this) { a } }
        c.apply { synchronized(this) { a } }
    }
}
class L2 : java.util.AbstractList<Int>() {
    override val size = 1
    override fun get(index: Int) = 1
    @GuardedBy("this") private var a = 1
    fun f(m: MutableList<Int>, r: List<Int>, s: Set<Int>) {
        m.apply { synchronized(this) { a } }
        r.apply { synchronized(this) { a } }
        s.apply { synchronized(this) { a } }
    }
}
class E1 : Exception(), Comparable<E1>, CharSequence {
    @GuardedBy("this") private var a = 1
    override fun compareTo(other: E1) = 1
    override val length = 1
    override fun get(index: Int) = 'a'
    override fun subSequence(startIndex: Int, endIndex: Int) = this
    fun f(t: Throwable, e: Exception, c: Comparable<E1>, s: CharSequence, r: RuntimeException) {
        t.apply { synchronized(this) { a } }
        e.apply { synchronized(this) { a } }
        c.apply { synchronized(this) { a } }
        s.apply { synchronized(this) { a } }
        r.apply { synchronized(this) { a } }
    }
    @Suppress("PLATFORM_CLASS_MAPPED_TO_KOTLIN")
    fun g(t: java.lang.Throwable, c: java.lang.Comparable<E1>, s: java.lang.CharSequence, o: java.lang.Object) {
        t.apply { synchronized(this) { a } }
        c.apply { synchronized(this) { a } }
        s.apply { synchronized(this) { a } }
        o.apply { synchronized(this) { a } }
    }
}
class M1 : AbstractMap<Int, Int>() {
    override val entries = setOf<Map.Entry<Int, Int>>()
    @GuardedBy("this") private var a = 1
    fun f(m: MutableMap<Int, Int>, r: Map<Int, Int>, h: HashMap<Int, Int>) {
        m.apply { synchronized(this) { a } }
        r.apply { synchronized(this) { a } }
        h.apply { synchronized(this) { a } }
    }
}
class N1 : Number() {
    @GuardedBy("this") private var a = 1
    override fun toByte() = 1.toByte(); override fun toDouble() = 1.0; override fun toFloat() = 1f; override fun toInt() = 1; override fun toLong() = 1L; override fun toShort() = 1.toShort()
    @Suppress("PLATFORM_CLASS_MAPPED_TO_KOTLIN")
    fun f(n: Number, m: java.lang.Number) { n.apply { synchronized(this) { a } }; m.apply { synchronized(this) { a } } }
}
class F1 : () -> Int {
    @GuardedBy("this") private var a = 1
    override fun invoke() = 1
    fun f(n: () -> Int, m: Function<Int>, k: Function0<Int>, x: (Int) -> Int) { n.apply { synchronized(this) { a } }; m.apply { synchronized(this) { a } }; k.apply { synchronized(this) { a } }; x.apply { synchronized(this) { a } } }
}
