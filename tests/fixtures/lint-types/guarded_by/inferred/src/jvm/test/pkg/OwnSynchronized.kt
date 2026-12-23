package test.pkg

import androidx.annotation.GuardedBy
import java.util.concurrent.locks.Lock
import java.util.concurrent.locks.ReentrantLock
import java.util.concurrent.locks.ReentrantReadWriteLock
import kotlin.concurrent.read
import kotlin.concurrent.write
import kotlin.concurrent.withLock as within

typealias Locky = ReentrantLock
fun <T> synchronized(a: String, b: () -> T) = b()
inline fun <T> locked(l: Any, b: () -> T): T = kotlin.synchronized(l, b)
class Gen<T : Any>(@GuardedBy("this") var item: T, private val l: Lock) {
    @GuardedBy("this") var list: MutableList<T> = mutableListOf()
    @GuardedBy("this") val map = mutableMapOf<T, List<T>>()
    @GuardedBy("l") fun <R : T> put(r: R): R = r
    @GuardedBy("l") fun over(a: Int) {}
    @GuardedBy("l") fun over(a: String) {}
    fun over(a: Long) {}
    fun over(a: Any?) {}
    fun use(g: Gen<String>, h: Gen<*>, i: Gen<out Any>) {
        g.item = "" ; g.item.length; h.item; i.item.toString(); g.list += "a"; g.map["a"] = listOf(g.item)
        over(1); over("a"); over(1L); over(null); over(a = 1); over(a = "x"); over('c'); over(1.0)
        g.put("a"); h.toString(); put(item)
    }
    fun locks() {
        l.within { put(item) }
        l.lock(); try { over(1) } finally { l.unlock() }
        synchronized("a") { item }
        kotlin.synchronized(this) { item; list; map }
        synchronized(lock = this) { item }
        synchronized(block = { item }, lock = this)
        locked(this) { item }
        locked(b = { item }, l = this)
        this.let { synchronized(it) { item } }
        val me = this; synchronized(me) { item }
        with(this) { synchronized(this) { item } }
        val t = object { val self = this@Gen }; synchronized(t.self) { item }
    }
}
class Rw {
    private val rw = ReentrantReadWriteLock()
    private val r get() = rw.readLock()
    private val w = rw.writeLock()
    val own = Locky()
    @GuardedBy("rw") private var a = 0
    @GuardedBy("rw.readLock()") private var b = 0
    @GuardedBy("w") private var c = 0
    @GuardedBy("own") private var d = 0
    @GuardedBy("r") private var e = 0
    fun f() {
        rw.read { a; b; c }; rw.write { a; b; c = 1 }; rw.readLock().lock(); b; rw.readLock().unlock(); b
        w.within { a; c; b }; r.lock(); e; r.unlock(); own.within { d }; own.lock(); d; own.unlock(); d
        own.lockInterruptibly(); d; if (own.tryLock()) { d }; own.tryLock(1, java.util.concurrent.TimeUnit.SECONDS); d
        kotlin.synchronized(rw) { a }; kotlin.synchronized(own) { d }
        while (true) { own.lock(); d; own.unlock(); d; break }
        do { own.lock(); d } while (d == 1); d; own.unlock()
        for (i in 0..d) { d }; own.within label@{ d; return@label }
        own.within(fun() { d }); own.within(::g)
    }
    @GuardedBy("own") fun g() {}
    @GuardedBy("own", "rw") fun gg() { d; a; g() }
    @com.google.errorprone.annotations.concurrent.GuardedBy("own") fun gh() { d; a; g() }
    @Synchronized private fun h() = run { gg(); gh(); d }
}
enum class En(val l: Any = Any()) {
    X { @GuardedBy("l") private var z = 1; @GuardedBy("this") val y = 1; override fun q() { z; y; w; synchronized(l) { z } } }, Y;
    @GuardedBy("this") internal var w = 1
    open fun q() { w; X.w; Y.w; synchronized(X) { X.w }; synchronized(this) { X.w; w; this.w; ordinal } }
}
interface Dl { @GuardedBy("this") fun m(); @get:GuardedBy("this") val p: Int }
class DlI(val i: Dl) : Dl by i { fun z() { m(); p; i.m(); this.m(); super<Dl>.m() } }
sealed interface Sl { @GuardedBy("this") val v: Int; data class A(override val v: Int) : Sl; data class B(@GuardedBy("this") override val v: Int) : Sl }
fun sl(s: Sl) { s.v; when (s) { is Sl.A -> s.v; is Sl.B -> s.v }; if (s is Sl.B) { s.v; synchronized(s as Any) { s.v } }; (s as Sl.B).v; (s as? Sl.A)?.v; val (q) = s as Sl.B; s.copy(v = 1).v }
