package more

import androidx.annotation.GuardedBy
import java.util.Optional
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

open class A { @GuardedBy("this") open fun g() = 1; @GuardedBy("this") open val p get() = 1; @GuardedBy("this") fun o(i: Any) = 1; var next: A? = null; @GuardedBy("this") var q: A? = null }
class B : A() { override fun g() = 1; override val p get() = 1; fun o(i: Int) = 1; fun o(s: String) = 1 }
@GuardedBy("MoreKt.class") fun A?.ext() = 1
@GuardedBy("MoreKt.class") fun A.ext2() = 1
fun A?.ext2() = 1
fun nulls() { var a: A? = null; a?.g(); a.ext(); a.ext2(); a = A(); a.g(); a.ext(); a.ext2(); a = null; a?.g(); a.ext(); a.ext2(); a = a?.next; a?.g(); a!!.g(); a.ext2() }
fun walk(h: A?) { var n = h; while (n != null) { n.g(); n.ext2(); n.p; n = n.next }; n?.g(); n.ext2(); var m: A = h ?: return; while (true) { m = m.next ?: break; m.g(); m.p }; m.g() }
fun ovl(b: B, a: A) { b.o(1); b.o(""); b.o(1L); a.o(1); (b as A).o(1); if (a is B) { a.o(1); a.o(""); a.o('c'); (a as A).o(1) }; with(b) { o(1); o(2L); this.o(1) }; with(a) { o(1); if (this is B) o(1) } }
fun swap(a: A, b: B) { var x: A = a; x.g(); x.ext2(); if (x is B) { x.g(); x = a; x.g() }; var y = b; y.g(); y = B(); y.g(); y.o(1); y.o(1L); var z: A? = b; z?.g(); z?.p; z = b; z.g() }
class S { private val lock = Any(); private val l = ReentrantLock(); @GuardedBy("lock") private val list = ArrayList<Int>(); @GuardedBy("lock") private var map: MutableMap<String, A> = HashMap(); @GuardedBy("l") private var c = 0; @GuardedBy("lock") private var job: Runnable? = null; @GuardedBy("lock") private val arr = IntArray(3)
    fun add(i: Int) { list.add(i); list += i; list[0]; list[0] = 1; list.size; map["a"] = A(); map["a"]?.g(); map.getOrPut("b") { A() }; map -= "a"; arr[0]++; arr[0] += 1; i in list; list.forEach { }; for (x in list) x; val (x, y) = list; job?.run(); job = null; job = Runnable { list.clear() }; job!!.run() }
    fun held(i: Int) = synchronized(lock) { list.add(i); list += i; list[0] = 1; map["a"] = A(); arr[0]++; job = Runnable { list.clear() }; list.forEach { list.add(it) }; map.forEach { (k, v) -> list.size }; map.forEach { k, v -> list.size }; map.computeIfAbsent("a") { list.size; A() }; map.getOrPut("b") { list.size; A() }; list.removeAll { list.size == 1 }; list.removeIf { list.size == 1 }; list.sortBy { list.size }; list.sortWith { a, b -> list.size }; list.map { list.size }.filter { list.size == it }; list.asSequence().map { list.size }.toList(); list.replaceAll { list.size }; list.iterator().forEachRemaining { list.size }; list.stream().map { list.size }; Optional.of(1).map { list.size }.ifPresent { list.size } }
    fun opt(o: Optional<Int>) { synchronized(lock) { o.map { list.size }; o.ifPresent { list.size }; o.orElseGet { list.size }; o.isPresent.let { list.size } }; o.map { list.size } }
    fun ret(): List<Int> { synchronized(lock) { return list }; return list }
    fun ret2() = synchronized(lock) { ArrayList(list) }.also { list }
    fun nest() { synchronized(lock) { l.withLock { c; list }; c; synchronized(l) { c } }; l.withLock { synchronized(lock) { c; list }; list } }
    fun str() = "S(${list.size}, $c, ${synchronized(lock) { "$list" }})"
    override fun toString() = "$list"; override fun hashCode() = list.hashCode(); override fun equals(other: Any?) = other is S && other.list == list && synchronized(other.lock) { other.list == list }
    val sz get() = synchronized(lock) { list.size }; val sz2: Int get() { return list.size }; val sz3 by lazy { list.size }; val sz4 by lazy(lock) { list.size }
    init { list.add(1); Runnable { list.add(1) }; synchronized(lock) { } } ; constructor() { list.add(1) }; constructor(i: Int) : this() { list }
    companion object { fun x(s: S) { s.list; synchronized(s.lock) { s.list; s.map }; s.apply { synchronized(lock) { list } ; list }; s.run { synchronized(this) { list } }; s.l.withLock { s.c }; with(s) { l.withLock { c } } } }
    operator fun component1() = list; operator fun get(i: Int) = list[i]; operator fun iterator() = list.iterator(); operator fun S.plus(o: S) = list + o.list + this@S.list + this@plus.list
    inner class I { fun f() { list; synchronized(lock) { list }; synchronized(this) { list }; synchronized(this@S.lock) { list; this@S.list }; synchronized(this@S) { list } } }
}
fun <T> T.my(b: T.() -> Unit) { b() }
inline fun <T> T.myi(b: T.() -> Unit) { b() }
inline fun <T> myc(crossinline b: () -> T) = { b() }
inline fun <T> myn(noinline b: () -> T, c: () -> T) { c(); b }
inline fun <T> myd(i: Int = 1, b: () -> T, vararg v: Int) = b()
fun A.scopes() { synchronized(this) { my { g() }; myi { g() }; myc { g() }; myn({ g() }) { g() }; myn(c = { g() }, b = { g() }); myd { g() }; myd(b = { g() }); myd(2, { g() }, 1); myd(g(), { g() }, g()); g().let { g() }; run(fun() { g() }); run(::g); let(A::g); apply { this.g(); g(); this@scopes.g() }; also { it.g(); g() }; with(this) { g() }; takeIf { it.g(); true }; repeat(2) { g() }; use2 { g() } } }
fun use2(b: () -> Unit) {}
