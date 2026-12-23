package test.pkg.kmp

import androidx.annotation.GuardedBy

actual class Loc(actual val s: String)
actual fun make(): Deleg = TODO()
actual fun loc(): Loc = Loc("")
actual val dele: Deleg get() = TODO()
actual fun over(a: Int): Deleg = make()
private val d = make()
private val e: Deleg = make()
fun j1(l: Loc) { d.plain(); d.with(l); d.lst(listOf(l)); d.ret(); d.p; d.q; d.gen(l) }
fun j2(l: Loc) { e.plain(); e.with(l); e.lst(listOf(l)); e.ret(); e.p; e.q; e.gen(l); e.gen(1); with(e) { l.ext() } }
fun j3() { dele.plain(); make().plain(); make().q; over(1).plain(); dele.q; e.with(loc()); e.gen(loc()) }
class Hj { @GuardedBy("this") private var l: Loc? = null; @GuardedBy("this") private var i = 1; fun u() { l; i }; fun u(l: Loc) { this.l = l; i } 
    @GuardedBy("this") fun a(l: Loc?) {}; fun v() { a(null); a(l); a(loc()) } }
