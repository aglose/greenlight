package test.pkg.casts

import androidx.annotation.GuardedBy
import android.content.Context
import android.view.View

val String.extra get() = 1
fun String.extraFun() = 1
val Context.packageLabel get() = 2

class Resolve(context: Context, v: View) {
    private val lock = Any()
    @GuardedBy("lock") private val size = 1
    @GuardedBy("lock") private val extra = 1
    @GuardedBy("lock") private fun extraFun() = 1
    @GuardedBy("lock") private var context2 = context
    @GuardedBy("lock") private var tag: Any? = null
    @GuardedBy("lock") private var id = 1
    @GuardedBy("lock") private fun toStringX() = 1
    @GuardedBy("lock") private val length get() = 1
    @GuardedBy("lock") private fun count() = 1
    @GuardedBy("lock") private val first = 1
    @GuardedBy("lock") private val key = 1
    @GuardedBy("lock") private val name = "n"
    @GuardedBy("lock") private fun close() {}
    @GuardedBy("lock") private fun run(b: Runnable) {}
    @GuardedBy("lock") private fun f(x: Int) = 1
    private fun f(x: Long) = 1
    private fun f(x: String?) = 1
    @GuardedBy("lock") private fun g(x: Any) = 1
    private fun g(x: String) = 1
    private fun h(vararg x: Int) = 1
    @GuardedBy("lock") private fun h(x: Int) = 1
    @GuardedBy("lock") private fun lambda(b: () -> Unit) = 1
    private fun lambda(b: (Int) -> Unit, c: Int = 1) = 1
    @GuardedBy("lock") private fun def(a: Int, b: Int = 1) = 1
    private fun def(a: Int) = 1
    private val view = v

    fun a(l: List<Int>) = with(l) { size }
    fun b() = "x".run { extra + extraFun() }
    fun b2() = "x".extra + "x".extraFun() + "x".length
    fun c() = "x".apply { length; count() }
    fun d(v: View) = v.apply { tag; id; tag = 1; id = 2; context; context2 }
    fun d2(v: View) = v.also { tag; id }
    fun d3() = view.run { this@Resolve.tag; tag; this.tag }
    fun e(m: Map<String, Int>) = m.forEach { (key, value) -> key + value }
    fun e2(m: Map<String, Int>) = m.entries.map { it.key }
    fun e3(m: Map.Entry<String, Int>) = m.run { key }
    fun f1() { f(1); f(1L); f("s"); f(null); f('c'.code) }
    fun g1() { g(1); g("s"); g("s" as Any); g(null ?: "x") }
    fun h1() { h(1); h(1, 2); h(); h(*intArrayOf(1)) }
    fun l1() { lambda { }; lambda({ }); lambda { x: Int -> }; lambda { it + 1 } }
    fun de() { def(1); def(1, 2); def(a = 1); def(1, b = 2) }
    fun th(t: Thread) { t.name; t.run { name }; t.apply { name = "x" }; Thread("x").name }
    fun cl(c: java.io.Closeable) { c.close(); c.use { close() }; c.use { it.close() }; with(c) { close() } }
    fun li(l: MutableList<Int>) { l.first(); l.first { it > 1 }; l.run { first() }; l.run { first } }
    fun ob() = object : Thread() { val key = 2; fun q() { name; id; key; close() } }
    fun ob2() = object : View(context2) { fun q() { tag; id; size; context2 } }
    fun ne() { Nested().size; Nested().run { size } }
    inner class In { val id = 3; fun q() { id; tag; this@Resolve.id; name } }
    class Nested { val size = 1; fun q() = size }
    enum class E { A; fun q() { name; ordinal } }
    fun en(e: E) { e.name; E.A.name; e.run { name } }
}

class Dsl {
    @GuardedBy("this") var title = ""
    @GuardedBy("this") operator fun get(i: Int) = i
    @GuardedBy("this") operator fun set(i: Int, v: Int) {}
    @GuardedBy("this") operator fun invoke() = 1
    @GuardedBy("this") infix fun with2(i: Int) = i
    @GuardedBy("this") operator fun plus(i: Int) = i
    @GuardedBy("this") operator fun component1() = 1
    @GuardedBy("this") operator fun iterator() = listOf(1).iterator()
    @GuardedBy("this") operator fun contains(i: Int) = true
    @GuardedBy("this") operator fun compareTo(i: Dsl) = 1
    @GuardedBy("this") override fun equals(other: Any?) = true
    @GuardedBy("this") operator fun inc() = this
    @GuardedBy("this") operator fun getValue(a: Any?, b: Any?) = 1
}

fun dsl(block: Dsl.() -> Unit) = Dsl().apply(block)

fun useDsl(d: Dsl) {
    dsl { title = "x"; this.title = "y" }
    dsl { with2(1); this with2 1; get(1); this[1]; this() ; invoke() }
    d[1]; d[1] = 2; d(); d with2 1; d + 1; d == d; d > d; 1 in d
    var e = d; e++; e += 1
    val (a) = d; for (i in d) {}
    val z by d
    d.invoke(); d.plus(1); d.with2(1); d.get(1); d.set(1, 1); d.component1()
    synchronized(d) { d(); d[1]; d with2 1; d.title }
}
