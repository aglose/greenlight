package test.pkg.anon

import android.view.View
import androidx.annotation.GuardedBy

interface Cb { fun run() }
open class Par { @GuardedBy("this") var p = 0 }
class Anon(val view: View) : Par(), Cb, Runnable {
    @GuardedBy("this") private var x = 0
    @GuardedBy("Anon.this") private var y = 0
    @GuardedBy("Anon.class") private var z = 0
    override fun run() {}
    fun a() = object { fun q() { synchronized(this) { x; y; z; p } } }
    fun b() = object : Cb { override fun run() { synchronized(this) { x; y; z; p } } }
    fun c() = view.setOnClickListener(object : View.OnClickListener { override fun onClick(v: View) { synchronized(this) { x; y; p } } })
    fun d() = object : Cb, View.OnClickListener { override fun run() { synchronized(this) { x; y; p } }; override fun onClick(v: View) { } }
    fun e() = object : View.OnClickListener, Cb { override fun run() { synchronized(this) { x; y; p } }; override fun onClick(v: View) { } }
    fun f() = object : Par() { fun q() { synchronized(this) { x; y; p; this.p } } }
    fun g() = object : Par(), Cb { override fun run() { synchronized(this) { x; y; p } } }
    fun h() = object : Cb, Par() { override fun run() { synchronized(this) { x; y; p } } }
    fun i() = object { @Synchronized fun q() { x; y; p } }
    fun j() = object : Cb { @Synchronized override fun run() { x; y; p } }
    fun k() = object : Par() { @Synchronized fun q() { x; y; p } }
    fun l() { class L { fun q() { synchronized(this) { x; y; p } } }; class M : Par() { fun q() { synchronized(this) { x; y; p } } }; class N : Cb { override fun run() { synchronized(this) { x; y; p } } } }
    fun m() { val o = object { var w = 1 }; synchronized(o) { x; y }; o.run { synchronized(this) { x; y } }; o.apply { synchronized(this@Anon) { x } } }
    fun n() = object : Thread() { override fun run() { synchronized(this) { x; p } } }
    fun o() = object : Any() { fun q() { synchronized(this) { x; p } } }
    fun p1() = Any().apply { synchronized(this) { x; p } }
    fun p2() = view.apply { synchronized(this) { x; p } }
    fun p3() = (this as Cb).apply { synchronized(this) { x; p } }
    fun p4() = (this as Runnable).run { synchronized(this) { x; p } }
    fun p5() = (this as Any).let { synchronized(it) { x; p } }
    fun <T> T.p6() = synchronized(this as Any) { x; p }
    fun <T : Any> T.p7() = synchronized(this) { x; p }
    fun <T : Par> T.p8() = synchronized(this) { x; p }
    fun Any.p9() = synchronized(this) { x; p }
    fun Cb.q1() = synchronized(this) { x; p }
    fun Par.q2() = synchronized(this) { x; p }
    fun List<Int>.q3() = synchronized(this) { x; p }
    inner class In { fun q() { synchronized(this) { x; p }; synchronized(this@Anon) { x; p; y } } }
    companion object { @GuardedBy("Anon.class") var s = 1; fun q() { synchronized(this) { s }; synchronized(Anon::class.java) { s } } }
}
val topO = object { @GuardedBy("this") var i = 1; fun q() { synchronized(this) { i }; i } }
val topP = object : Par() { fun q() { synchronized(this) { p }; p } }
