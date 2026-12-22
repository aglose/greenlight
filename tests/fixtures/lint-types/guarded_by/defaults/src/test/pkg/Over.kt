package test.pkg.over

import androidx.annotation.GuardedBy
import java.util.concurrent.locks.Lock

interface Df { @GuardedBy("this") fun a(x: Int = 1, y: Int = 2); fun b(x: Int = 1) ; @GuardedBy("this") fun c(x: Int = 1); fun lk(i: Int = 1): Lock }
interface Dg { @GuardedBy("Dg.class") fun c(x: Int = 1) }
abstract class Ab<T> { @GuardedBy("this") open fun g(t: T? = null, l: List<T> = listOf()) {}; @GuardedBy("this") open fun h(t: T, i: Int = 1) {}; @GuardedBy("this") open fun k(a: Int = 1, b: () -> Unit) {}; open fun h(t: T, i: String = "") {} }
class Ac : Ab<String>() { @GuardedBy("Ac.class") override fun g(t: String?, l: List<String>) {}; override fun h(t: String, i: Int) {}; @GuardedBy("Ac.class") override fun k(a: Int, b: () -> Unit) {}; fun u() { g(); g("a"); h("a", 1); k { }; k(1) { }; this.g(); super.g(); super.k { } } }
class Ad : Ab<Int>() { fun u() { g(); k { }; h(1, 1) } }
open class Di : Df { @GuardedBy("Di.class") override fun a(x: Int, y: Int) {}; @GuardedBy("this") override fun b(x: Int) {}; override fun c(x: Int) {}; override fun lk(i: Int): Lock = TODO(); fun u() { a(); a(y = 1); b(); c(); lk().lock(); c(1); lk().unlock() } }
fun use(d: Df, i: Di, g: Ab<String>, c: Ac, n: Df?) { d.a(); i.a(); g.g(); c.g(); c.h("a", 1); n?.a(); (n as Di).a(); (n as? Di)?.b(); if (d is Di) { d.a(); d.b(); d.c() }; val z = object : Df by d { override fun a(x: Int, y: Int) {} }; z.a(); z.c(); with(i) { a(); d.run { a(); b(); c() } }; c.apply { g(); k { } } }
