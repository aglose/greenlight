package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200) fun need(a: Any? = null) = 1
@RequiresSchemaVersion(major = 1, minor = 200) @Deprecated("", level = DeprecationLevel.HIDDEN) fun h1() = 1
@RequiresSchemaVersion(major = 1, minor = 200) @Deprecated("", ReplaceWith("x"), DeprecationLevel.HIDDEN) fun h2() = 1
@RequiresSchemaVersion(major = 1, minor = 200) @Deprecated("", level = DeprecationLevel.ERROR) fun h3() = 1
@RequiresSchemaVersion(major = 1, minor = 200) @Deprecated("HIDDEN") fun h4() = 1
@RequiresSchemaVersion(major = 1, minor = 200) @SinceKotlin("9.9") fun h5() = 1
@RequiresSchemaVersion(major = 1, minor = 200) @SinceKotlin("1.0") fun h6() = 1
@RequiresSchemaVersion(major = 1, minor = 200) @DeprecatedSinceKotlin(hiddenSince = "1.0") @Deprecated("") fun h7() = 1
@RequiresSchemaVersion(major = 1, minor = 200) @RequiresOptIn fun h8() = 1
@RequiresSchemaVersion(major = 1, minor = 200) private fun h9() = 1
@Suppress("DEPRECATION_ERROR") fun a() { h1(); h2(); h3(); h4(); h5(); h6(); h7(); h8(); h9() }
class C1 @Deprecated("", level = DeprecationLevel.HIDDEN) @RequiresSchemaVersion(major = 1, minor = 200) constructor()
class C2 @JvmSynthetic @RequiresSchemaVersion(major = 1, minor = 200) constructor()
class C3 @SinceKotlin("9.9") @RequiresSchemaVersion(major = 1, minor = 200) constructor()
@Deprecated("", level = DeprecationLevel.HIDDEN) class C4 @RequiresSchemaVersion(major = 1, minor = 200) constructor() { @RequiresSchemaVersion(major = 1, minor = 200) fun f() = 1 }
@SinceKotlin("9.9") class C5 @RequiresSchemaVersion(major = 1, minor = 200) constructor() { @RequiresSchemaVersion(major = 1, minor = 200) fun f() = 1 }
@SinceKotlin("9.9") object C6 { @RequiresSchemaVersion(major = 1, minor = 200) fun f() = 1 }
@Deprecated("", level = DeprecationLevel.HIDDEN) object C7 { @RequiresSchemaVersion(major = 1, minor = 200) fun f() = 1 }
open class C8 @Deprecated("", level = DeprecationLevel.HIDDEN) @RequiresSchemaVersion(major = 1, minor = 200) constructor()
class C9 : C8()
class C10 { @Deprecated("", level = DeprecationLevel.HIDDEN) @RequiresSchemaVersion(major = 1, minor = 200) constructor(n: Int); constructor() : this(1) }
fun c(x: C4, y: C5) { C1(); C2(); C3(); C4(); C5(); C4().f(); C5().f(); C6.f(); C7.f(); x.f(); y.f(); object : C8() {} }
interface I { @RequiresSchemaVersion(major = 1, minor = 200) fun f(): Int; @RequiresSchemaVersion(major = 1, minor = 200) @Deprecated("", level = DeprecationLevel.HIDDEN) fun g(): Int; @RequiresSchemaVersion(major = 1, minor = 200) @JvmSynthetic fun h(): Int; @RequiresSchemaVersion(major = 1, minor = 200) @SinceKotlin("9.9") fun i(): Int }
class J : I { @Deprecated("", level = DeprecationLevel.HIDDEN) override fun f() = 1; override fun g() = 1; override fun h() = 1; @JvmSynthetic override fun i() = 1 }
class K : I { @JvmSynthetic override fun f() = 1; @Deprecated("", level = DeprecationLevel.HIDDEN) override fun g() = 1; @SinceKotlin("9.9") override fun h() = 1; override fun i() = 1 }
class L(i: I) : I by i
fun d(i: I, j: J, k: K, l: L) { i.f(); i.g(); i.h(); i.i(); j.f(); j.g(); j.h(); j.i(); k.f(); k.g(); k.h(); k.i(); l.f(); l.g(); l.h(); l.i() }
context(i: I) @RequiresSchemaVersion(major = 1, minor = 200) fun ctx() = 1
context(I) @RequiresSchemaVersion(major = 1, minor = 200) fun ctx2() = 1
fun e(i: I) { with(i) { ctx(); ctx2(); f(); context(this) { need() } } }
context(i: I) fun ctx3(a: Int = need()) = need()
context(i: I) val ctx4 get() = need()
class M { context(i: I) @RequiresSchemaVersion(major = 1, minor = 200) fun m() = need(); context(i: I) private fun n() { need(); m() } }
fun h1() = 2
fun f1() { h1() }
@RequiresSchemaVersion(major = 1, minor = 200) fun <T> dup(a: T) = 1
@Deprecated("", level = DeprecationLevel.HIDDEN) fun dup(a: String) = 1
fun f2() { dup(""); dup(1) }
@RequiresSchemaVersion(major = 1, minor = 200) fun oa(a: Int) = 1
fun oa(a: Long) = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun ob(a: Any) = 1
fun ob(a: CharSequence) = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun oc(vararg a: Int) = 1
fun oc(a: Int) = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun od(a: Int, b: Int = 1) = 1
fun od(a: Int) = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun oe(f: () -> Unit) = 1
fun oe(f: (Int) -> Unit) = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun of(f: Runnable) = 1
fun of(f: () -> Unit) = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun Any.og() = 1
fun String.og() = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun oh(a: Byte) = 1
fun oh(a: Int) = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun oi(a: List<Any>) = 1
fun oi(a: Set<Any>) = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun oj(a: Int?) = 1
fun oj(a: Any) = 1
class O { @RequiresSchemaVersion(major = 1, minor = 200) fun f(a: Int) = 1; @RequiresSchemaVersion(major = 1, minor = 200) fun g() = 1; val h = { 1 }; @RequiresSchemaVersion(major = 1, minor = 200) fun h() = 1; companion object { @RequiresSchemaVersion(major = 1, minor = 200) fun k() = 1; fun g() = 1 }; fun k() = 2; fun t() { g(); k(); h() } }
fun O.f(a: Int) = 2
fun O.g() = 2
fun O.f(a: String) = 2
fun f3(o: O, n: Int, s: String, c: Char, b: Byte, a: Any) {
    oa(1); oa(1L); oa(n); oa(b.toInt()); oa(3_000_000_000); ob(""); ob(1); ob(a); oc(1); oc(1, 2); oc(); oc(*intArrayOf(1)); od(1); od(1, 2); od(a = 1); od(a = 1, b = 2); oe { }; oe { -> }; oe { x -> }; oe { it + 1 }; oe(fun() {}); of { }; of(Runnable { }); s.og(); a.og(); 1.og(); (s as Any).og()
    oh(1); oh(b); oh(n); oi(listOf(1)); oi(setOf(1)); oj(1); oj(null); oj(a); o.f(1); o.f(""); o.g(); o.h(); o.k(); O.k(); O.g(); O.h; if (a is String) { a.og(); ob(a) }; when (a) { is String -> ob(a); is Int -> oa(a) }
    val need = { 1 }; need(); fun h9() = 1; h9(); run { val h9 = { 1 }; h9() }; with(o) { h(); g(); f(1); f("") }; o.run { this.f(1); f("") }
}
