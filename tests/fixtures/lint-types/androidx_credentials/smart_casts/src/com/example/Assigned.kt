package com.example

import android.app.Activity
import android.content.*
import androidx.credentials.*
import kotlin.contracts.*

typealias M = CredentialManager
typealias R = GetCredentialRequest
typealias W = MutableContextWrapper
operator fun Context.plus(o: Context): W = W(this)
operator fun Context.inc(): W = W(this)
operator fun Context.dec(): Context = W(this)
class Bx(var c: Context)

suspend fun a1(m: M, r: R, a: Activity, b: Boolean) { var c: Context; c = if (b) W(a) else W(a.application); m.getCredential(c, r) }
suspend fun a2(m: M, r: R, a: Activity, b: Boolean) { var c: Context; c = when { b -> W(a); else -> W(a.application) }; m.getCredential(c, r) }
suspend fun a3(m: M, r: R, a: Activity, n: W?) { var c: Context; c = n ?: W(a); m.getCredential(c, r) }
suspend fun a4(m: M, r: R, a: Activity) { var c: Context; c = try { W(a) } catch (e: Exception) { W(a) }; m.getCredential(c, r) }
suspend fun a5(m: M, r: R, a: Activity) { var c: Context; c = object : MutableContextWrapper(a) {}; m.getCredential(c, r) }
suspend fun a6(m: M, r: R, a: Activity, b: Boolean) { val c: Context; if (b) { c = W(a) } else { c = W(a) }; m.getCredential(c, r) }
suspend fun a7(m: M, r: R, a: Activity, b: Boolean) { val c: Context; if (b) c = W(a) else c = a; m.getCredential(c, r) }
suspend fun a8(m: M, r: R, a: Activity, l: List<Context>) { for (x in l) { val c: Context; c = (if (true) W(a) else W(x)); m.getCredential(c, r) } }
suspend fun a9(m: M, r: R, a: Activity) { var c: Context; c = a; c += a; m.getCredential(c, r) }
suspend fun a10(m: M, r: R, a: Activity) { var c: Context; c = a; c++; m.getCredential(c, r) }
suspend fun a11(m: M, r: R, a: Activity) { var c: Context; c = a; ++c; m.getCredential(c, r) }
suspend fun a12(m: M, r: R, a: Activity) { var c: Context; c = a; c = c + a; m.getCredential(c, r) }
suspend fun a13(m: M, r: R, a: Activity) { var c: Context; c = a; c--; m.getCredential(c, r) }
suspend fun a14(m: M, r: R, a: Activity) { var c: Context; c = W(a).also { println(it) }; m.getCredential(c, r) }
suspend fun a15(m: M, r: R, a: Activity) { var c: Context; c = run { W(a) }; m.getCredential(c, r) }
suspend fun a16(m: M, r: R, a: Activity) { val c: Context; run { c = W(a) }; m.getCredential(c, r) }
suspend fun a17(m: M, r: R, a: Activity) { val b = Bx(a); b.c = W(a); m.getCredential(b.c, r) }
suspend fun a18(m: M, r: R, a: Activity) { var c: Context?; c = null; m.getCredential(c ?: return, r) }
suspend fun a19(m: M, r: R, a: Activity) { var c: Context?; c = a as? W; m.getCredential(c!!, r) }
suspend fun a20(m: M, r: R, a: Activity) { var c: Context?; c = a as? W; if (c != null) m.getCredential(c, r) }
suspend fun a21(m: M, r: R, a: Context) { var c: Context; c = a.apply { check(this is W) } ; m.getCredential(c, r) }
suspend fun a22(m: M, r: R, a: Context) { val w = a as? W; if (w != null) m.getCredential(a, r) }
suspend fun a23(m: M, r: R, a: Context) { val ok = a is W; if (ok) m.getCredential(a, r) }
suspend fun a24(m: M, r: R, a: Context) { val ok = a is W; if (!ok) return; m.getCredential(a, r) }
suspend fun a25(m: M, r: R, a: Context) { (a as? W)?.let { m.getCredential(a, r) } }
suspend fun a26(m: M, r: R, a: Context) { (a as? W)?.baseContext ?: return; m.getCredential(a, r) }
suspend fun a27(m: M, r: R, a: Context?) { a as W?; m.getCredential(a!!, r) }
suspend fun a28(m: M, r: R, a: Context) { when (a) { is W, is Bz -> m.getCredential(a, r); else -> {} } }
class Bz(c: Context) : MutableContextWrapper(c)
suspend fun a29(m: M, r: R, a: Context) { if (a is Bz || a is W) m.getCredential(a, r) }
suspend fun a30(m: M, r: R, a: Context) { if (a is Activity || a is W) m.getCredential(a, r) }
suspend fun a31(m: M, r: R, a: Context) { if (a !is Activity) return; if (true) m.getCredential(a, r) }
suspend fun a32(m: M, r: R, a: Any) { if (a is Context) m.getCredential(a, r) }
suspend fun a33(m: M, r: R, a: Any) { if (a is Activity) m.getCredential(a, r) }
suspend fun a34(m: M, r: R, a: Any) { a as ContextWrapper; m.getCredential(a, r) }
suspend fun a35(m: M, r: R, a: Any?) { m.getCredential(a as Activity, r) }
suspend fun a36(m: M, r: R, a: Any?) { m.getCredential((a as? Activity)!!, r) }
suspend fun a37(m: M, r: R, a: Any?) { m.getCredential(a as? Activity ?: return, r) }
suspend fun a38(m: M, r: R, a: Any?) { val c = a as? Activity ?: return; m.getCredential(c, r) }
suspend fun a39(m: M, r: R, a: Any?) { val c = a as? Activity; requireNotNull(c); m.getCredential(c, r) }
suspend fun a40(m: M, r: R, a: Context?) { val c = requireNotNull(a); m.getCredential(c, r) }
suspend fun a41(m: M, r: R, a: Context?) { val c = checkNotNull(a as? Activity) { "x" }; m.getCredential(c, r) }
suspend fun a42(m: M, r: R, a: Context?) { val c = requireNotNull(a) as W; m.getCredential(c, r) }
suspend fun a43(m: M, r: R, a: Context?) { m.getCredential(requireNotNull(a), r) }
@OptIn(ExperimentalContracts::class) fun Context.assertM() { contract { returns() implies (this@assertM is MutableContextWrapper) }; check(this is W) }
suspend fun a44(m: M, r: R, a: Context) { a.assertM(); m.getCredential(a, r) }
suspend fun a45(m: M, r: R, a: Context) { with(a) { assertM(); m.getCredential(this, r) } }
suspend fun a46(m: M, r: R, a: Context) { with(a) { check(this is W); m.getCredential(this, r) } }
suspend fun Context.a47(m: M, r: R) { check(this is W); m.getCredential(this, r) }
suspend fun Context.a48(m: M, r: R) { if (this !is W) return; m.getCredential(this@a48, r) }
suspend fun Context.a49(m: M, r: R) { m.getCredential(this, r) }
suspend fun a50(m: M, r: R, a: Context) { do { if (a is W) break } while (a !is W); m.getCredential(a, r) }
suspend fun a51(m: M, r: R, a: Context) { while (a !is W) { }; m.getCredential(a, r) }
suspend fun a52(m: M, r: R, a: Context, b: Boolean) { if (b) { a as W } else { a as Bz }; m.getCredential(a, r) }
suspend fun a53(m: M, r: R, b: Bx, d: Bx) { val a = b.c; if (a is W) m.getCredential(a, r) }
suspend fun a54(m: M, r: R, a: Activity) { var c: Context = a; c = W(a); m.getCredential(c, r) }
suspend fun a55(m: M, r: R, a: Activity) { var c: Context? = null; c = W(a); m.getCredential(c, r) }
suspend fun a56(m: M, r: R, a: Activity) { var c: Context? = null; if (c == null) c = W(a); m.getCredential(c, r) }
suspend fun a57(m: M, r: R, a: Activity) { var c: Context? = null; if (c == null) c = if (true) W(a) else W(a); m.getCredential(c, r) }
suspend fun a58(m: M, r: R, a: Activity) { var c: Context? = null; c = c ?: W(a); m.getCredential(c, r) }
suspend fun a59(m: M, r: R, a: Activity) { var c: Context?; c = null; c = c?.applicationContext ?: W(a); m.getCredential(c, r) }
suspend fun a60(m: M, r: R, a: Activity) { val c: Context; c = with(a) { W(this) }; m.getCredential(c, r) }
suspend fun a61(m: M, r: R, a: Activity) { val c: Context; c = @Suppress("x") W(a); m.getCredential(c, r) }
suspend fun a62(m: M, r: R, a: Activity) { val c: Context; c = l@ W(a); m.getCredential(c, r) }
suspend fun a63(m: M, r: R, a: Activity) { val c: Context; c = arrayOf(W(a))[0]; m.getCredential(c, r) }
suspend fun a64(m: M, r: R, a: Activity) { val c: Context; c = { W(a) }(); m.getCredential(c, r) }
suspend fun a65(m: M, r: R, a: Activity) { val c: Context; c = a + a; m.getCredential(c, r) }
suspend fun a66(m: M, r: R, a: Activity) { val c: Context; c = (a as Context).let(::W); m.getCredential(c, r) }
suspend fun a67(m: M, r: R, a: Activity) { val c: Context; c = -Neg(a); m.getCredential(c, r) }
class Neg(val c: Context) { operator fun unaryMinus() = W(c); operator fun invoke() = W(c); operator fun not() = W(c); operator fun rangeTo(o: Int) = W(c) }
suspend fun a68(m: M, r: R, a: Activity) { val c: Context; c = !Neg(a); m.getCredential(c, r) }
suspend fun a69(m: M, r: R, a: Activity) { val c: Context; c = Neg(a)..1; m.getCredential(c, r) }
suspend fun a70(m: M, r: R, a: Activity) { val c: Context; c = Neg(a)(); m.getCredential(c, r) }
infix fun Context.wr(x: Int) = W(this)
suspend fun a71(m: M, r: R, a: Activity) { val c: Context; c = a wr 1; m.getCredential(c, r) }
