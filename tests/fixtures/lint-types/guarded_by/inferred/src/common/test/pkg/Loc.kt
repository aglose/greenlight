package test.pkg.kmp

import androidx.annotation.GuardedBy

expect class Loc { val s: String }
expect fun make(): Deleg
expect fun loc(): Loc
expect val dele: Deleg
expect fun over(a: Int): Deleg
interface Deleg {
    @GuardedBy("this") fun plain() {}
    @GuardedBy("this") fun with(l: Loc) {}
    @GuardedBy("this") fun lst(l: List<Loc>) {}
    @GuardedBy("this") fun ret(): Loc
    @GuardedBy("this") fun Loc.ext() {}
    @get:GuardedBy("this") val p: Loc
    @get:GuardedBy("this") val q: Int
    @GuardedBy("this") fun gen(l: Any) {}
}
private val d = make()
private val e: Deleg = make()
fun u1(l: Loc) { d.plain(); d.with(l); d.lst(listOf(l)); d.ret(); d.p; d.q; d.gen(l) }
fun u2(l: Loc) { e.plain(); e.with(l); e.lst(listOf(l)); e.ret(); e.p; e.q; e.gen(l); e.gen(1); with(e) { l.ext() } }
fun u3() { dele.plain(); make().plain(); make().q; over(1).plain(); dele.q; e.with(loc()); e.gen(loc()) }
class H { @GuardedBy("this") private var l: Loc? = null; @GuardedBy("this") private var i = 1; fun u() { l; i }; fun u(l: Loc) { this.l = l; i } 
    @GuardedBy("this") fun a(l: Loc?) {}; fun v() { a(null); a(l); a(loc()) } }
@GuardedBy("this") private fun t1(l: Loc) {}
@GuardedBy("this") private val t2: Loc = loc()
fun u4(l: Loc) { t1(l); t2; make().let { it.plain() }; val z = make(); z.plain(); val y: Deleg = make(); y.plain(); y.q }
