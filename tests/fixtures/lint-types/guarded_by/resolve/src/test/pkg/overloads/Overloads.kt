package test.pkg.overloads

import androidx.annotation.GuardedBy

@JvmInline value class CId(val v: String)
interface Proc<T> {
    fun build(a: Boolean, d: Map<*, Any?>): T?
    fun build(a: Boolean, d: Map<*, Any?>, e: Map<CId, Map<*, Any?>>): T? = build(a = a, d = d)
}
class P1 : Proc<String> {
    override fun build(a: Boolean, d: Map<*, Any?>): String? = build(a = a, d = d, e = emptyMap())
    @GuardedBy("P1.class") override fun build(a: Boolean, d: Map<*, Any?>, e: Map<CId, Map<*, Any?>>): String? { return null }
}
class P2 {
    fun build(a: Boolean, d: Map<*, Any?>): String? = build(a = a, d = d, e = emptyMap())
    @GuardedBy("P2.class") fun build(a: Boolean, d: Map<*, Any?>, e: Map<CId, Map<*, Any?>>): String? { return null }
}
class P3 {
    fun build(a: Boolean): String? = build(a = a, e = emptyMap())
    @GuardedBy("P3.class") fun build(a: Boolean, e: Map<CId, Int>): String? { return null }
    fun use() = build(true, emptyMap())
}
class P4 {
    fun build(a: Boolean): String? = build(a = a, e = emptyMap())
    @GuardedBy("P4.class") fun build(a: Boolean, e: Map<String, Int>): String? { return null }
    @GuardedBy("P4.class") fun li(a: List<CId>) {}
    @GuardedBy("P4.class") fun ar(a: Array<CId>) {}
    @GuardedBy("P4.class") fun nu(a: CId?) {}
    @GuardedBy("P4.class") fun la(a: (CId) -> Unit) {}
    @GuardedBy("P4.class") fun va(vararg a: String) {}
    @GuardedBy("P4.class") fun <T : CId> ge(a: T) {}
    @GuardedBy("P4.class") fun lr(): List<CId> = emptyList()
    fun use() { li(emptyList()); ar(arrayOf()); nu(null); la { }; va("x"); ge(CId("")); lr() }
}
class P5 {
    @GuardedBy("P5.class") internal suspend fun acq(): String = acq2()
    @GuardedBy("P5.acq2()") internal fun acq2(): String = ""
    @GuardedBy("acq2()") internal suspend fun acq3(): String = acq2()
    @GuardedBy("acq4()") internal suspend fun acq4(): String = acq2()
    @GuardedBy("P5.acq5()") suspend fun acq5(): String = acq2()
}
class P6(private val p5: P5) {
    suspend fun u() { val t = p5.acq(); p5.acq2(); p5.acq3(); p5.acq4(); p5.acq5() }
}
fun prims() {
    var b = false; var i = 1; var n: Int? = 1; var s = ""; var a = arrayOf(1); var ia = intArrayOf(1); var f = { 1 }; var u = Unit; var c = CId("x"); var l = 1L to 2; var un = nope(); var an: Any = 1; var d: Double = 1.0; var t = Thread.State.NEW; var ch = 'c'; var ui = 1u; var nn: Nothing? = null; var cn: CId? = null; var li = listOf(1)
    synchronized(b) {}
    synchronized(i) {}
    synchronized(n!!) {}
    synchronized(s) {}
    synchronized(a) {}
    synchronized(ia) {}
    synchronized(f) {}
    synchronized(u) {}
    synchronized(c) {}
    synchronized(l) {}
    synchronized(un) {}
    synchronized(an) {}
    synchronized(d) {}
    synchronized(t) {}
    synchronized(ch) {}
    synchronized(ui) {}
    synchronized(li) {}
    synchronized(P7().x) {}
    g7()
}
class P7 {
    var x = 1; var y = arrayOf(1); var z: Runnable? = null; private var w = 1; private var q = "x"; var r: CId = CId("")
    @GuardedBy("this") fun u() {
        synchronized(x) {}; synchronized(y) {}; synchronized(z!!) {}; synchronized(w) {}; synchronized(q) {}; synchronized(r) {}
        g7()
    }
    fun v() = u()
}
@GuardedBy("P7.class") fun g7() {}
fun <T> prims2(p: T, q: Int) { var x = p; g7(); synchronized(x as Any) {}; var y: T = p; synchronized(y!!) {}; synchronized(y) {}; synchronized(q) {} }
fun <T : Any> prims3(p: T) { var x = p; g7(); synchronized(x) {} }
