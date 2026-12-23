package test.pkg.cast

import androidx.annotation.GuardedBy

interface F { @GuardedBy("this") fun size(): Int = 1; @get:GuardedBy("this") val p: Int get() = 1; val id: Box get() = Box(); fun un() = 1 }
open class Aa { @GuardedBy("Aa.class") open fun size(): Int = 1; @get:GuardedBy("Aa.class") open val p: Int get() = 1; open val id: Pl get() = Pl(); @GuardedBy("Aa.class") open fun un() = 1 }
class Box { @GuardedBy("this") fun use() {} }
class Pl { fun use() {} }
interface G { fun size(): Int = 2; val p: Int get() = 2; val id: Pl get() = Pl() }
fun F.a() { if (this is Aa) { size(); p; un() }; size() }
fun F.b() { if (this is G) { size(); p; un() }; size() }
fun F.c() { if (this !is Aa) return; size(); p; un() }
fun F.d() { when (this) { is Aa -> { size(); p }; is G -> size(); else -> size() } }
fun e(f: F) { if (f is Aa) { f.size(); f.p; f.un(); f.run { size(); p; un() }; with(f) { size(); p }; f.apply { un() }; f.let { it.size(); it.p } } }
fun g(f: F) { if (f is G) { f.size(); f.p; f.run { size(); p }; f.let { it.size() } } }
fun F.h() { (this as Aa).size(); size(); p }
fun F.i() { this as Aa; this.size(); size(); this.p; p; run { size() } }
fun F.j() { with(this as Aa) { size(); p }; if (this is Aa && size() == 1) { this.size() } }
fun k(f: Any) { if (f is F && f is Aa) { f.size(); f.p; f.run { size(); p } }; if (f is F) f.run { size(); p } }
open class M : F { fun m() { if (this is G) { size(); p; un() }; size() }; fun n() { if (this is Aa2) { p } } }
interface Aa2 { val p: String }
fun l(x: F?) { x?.run { if (this is Aa) { size(); p } }; if (x is Aa) x.size(); x?.let { if (it is Aa) it.size() } }
class La { val p = ""; fun size() = 3L }
fun F.n1() { val me = this; if (me is Aa) { size(); p; me.size() } }
fun F.n2() { when (val s = this) { is Aa -> { size(); s.size(); p }; else -> size() } }
fun F.n3() { if (this is List<*>) { size(); size }; p }
fun F.n4(o: Any) { if (o is Aa) { size(); p; o.size() }; if (this === o) { size(); p } }
fun F.n5() { if (this is Aa) { listOf(1).forEach { size(); p } }; fun x() { size() }; val r = object : Runnable { override fun run() { size(); p } } }
@GuardedBy("this") fun F.ext() {}
@GuardedBy("this") fun top() {}
open class Ea { fun ext() {}; fun top() {}; @GuardedBy("this") fun own() {} }
fun F.n6() { ext(); top(); if (this is Ea) { ext(); top(); own() } }
class Ou { @GuardedBy("this") fun own() {}; fun F.n7() { own(); if (this is Ea) { own(); this@Ou.own() } }; override fun equals(other: Any?): Boolean { if (this === other) return true; if (other !is Ou) return false; own(); other.own(); return other is Ea } }
