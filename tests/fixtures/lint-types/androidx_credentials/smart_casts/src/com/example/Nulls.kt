package com.example.nulls

import android.app.Activity
import android.content.*
import androidx.credentials.*

typealias M = CredentialManager
typealias R = GetCredentialRequest
typealias W = MutableContextWrapper
class H { var act: Activity? = null; val v: Context? = null; val lz: Context? by lazy { null } }
suspend fun a1(m: M, r: R, q: Context?, w: W) { if (q != null) return; m.getCredential(q!!, r) }
suspend fun a2(m: M, r: R, q: Context?, w: W) { if (q == null) m.getCredential((q ?: w).run { this }, r) }
suspend fun a3(m: M, r: R, q: Context?, w: W) { if (q == null) m.getCredential((q ?: w).also { }, r) }
suspend fun a4(m: M, r: R, q: Context?, w: W) { if (q == null) (q ?: w).let { m.getCredential(it, r) } }
suspend fun a5(m: M, r: R, q: Context?, w: W) { if (q == null) with(q ?: w) { m.getCredential(this, r) } }
suspend fun a6(m: M, r: R, q: Context?, w: W) { if (q == null) { val c = q ?: w; m.getCredential(c, r) } }
suspend fun a7(m: M, r: R, q: Context?, w: W) { if (q == null) { val c = (q ?: w).also { }; m.getCredential(c, r) } }
suspend fun a8(m: M, r: R, q: Context?, w: W) { if (q == null) m.getCredential(q ?: w, r) }
suspend fun a9(m: M, r: R, q: Context?, w: W) { val c = q?.let { it } ?: w; m.getCredential(c, r) }
suspend fun a10(m: M, r: R, q: Context?, w: W) { if (q == null) { val c = listOf(q ?: w).first(); m.getCredential(c, r) } }
suspend fun a11(m: M, r: R, q: Context?, w: W) { if (q == null) return; m.getCredential(q, r) }
suspend fun a12(m: M, r: R, h: H, w: W) { if (h.act == null) return; m.getCredential(h.act!!, r) }
suspend fun a13(m: M, r: R, h: H, w: W) { if (h.act == null) return; m.getCredential(requireNotNull(h.act), r) }
suspend fun a14(m: M, r: R, h: H, w: W) { if (h.act == null) h.act = Activity(); m.getCredential(h.act!!, r) }
suspend fun a15(m: M, r: R, h: H, w: W) { if (h.v == null) return; m.getCredential(h.v, r) }
suspend fun a16(m: M, r: R, q: Context?, w: W) { if (q != null) m.getCredential(q.applicationContext, r) }
suspend fun a17(m: M, r: R, q: Context?, w: W) { var c: Context? = null; val d = (c ?: w).also { c = it }; m.getCredential(d, r) }
suspend fun a18(m: M, r: R, q: Context?, w: W) { var c: Context? = null; m.getCredential((c ?: w).also { c = it }, r) }
suspend fun a19(m: M, r: R, q: Context?, w: W) { val c: Context? = null; m.getCredential((c ?: w).also { }, r) }
suspend fun a20(m: M, r: R, q: Context?, w: W) { when (q) { null -> m.getCredential((q ?: w).also { }, r); else -> m.getCredential(q, r) } }
suspend fun a21(m: M, r: R, q: Context?, w: W) { when { q == null -> m.getCredential((q ?: w).also { }, r); else -> m.getCredential(q, r) } }
suspend fun a22(m: M, r: R, q: Context?, w: W) { if (q is Activity) { val c = (q ?: w).also { }; m.getCredential(c, r) } }
suspend fun a23(m: M, r: R, q: Context?, w: W) { val c = (q as? W ?: w).also { }; m.getCredential(c, r) }
suspend fun a24(m: M, r: R, q: Context?, w: W) { val c = (q ?: w).also { }; m.getCredential(c, r) }
suspend fun a25(m: M, r: R, q: W?, a: Activity) { if (q == null) { val c = (q ?: a).also { }; m.getCredential(c, r) } }
suspend fun a26(m: M, r: R, q: Context?, w: W) { if (q != null) { val c = (q ?: w).also { }; m.getCredential(c, r) } }
suspend fun a27(m: M, r: R, q: W?, a: Context) { if (q != null) { val c = (q ?: a).also { }; m.getCredential(c, r) } }
suspend fun a28(m: M, r: R, q: W?, a: Context) { if (q != null) m.getCredential((q ?: a).also { }, r) }
suspend fun a29(m: M, r: R, q: W?, a: Context) { val c = W(a).also { }; m.getCredential((c ?: a).also { }, r) }
suspend fun a30(m: M, r: R, q: W?, a: Context) { m.getCredential((if (true) q!! else a).also { }, r) }
suspend fun a31(m: M, r: R, q: Context, a: Context) { if (q is W) m.getCredential((if (true) q else W(a)).also { }, r) }
suspend fun a32(m: M, r: R, q: Context, a: Context) { if (q is W) { val c = (if (true) q else W(a)).also { }; m.getCredential(c, r) } }
suspend fun a33(m: M, r: R, q: Context, a: Context) { if (q is W) { val c = listOf(q).first(); m.getCredential(c, r) } }
suspend fun a34(m: M, r: R, q: Context, a: Context) { if (q is W) { val c = q; m.getCredential(c, r) } }
suspend fun a35(m: M, r: R, q: Context, a: Context) { if (q is W) { val c by lazy { q }; m.getCredential(c, r) } }
suspend fun a36(m: M, r: R, q: Context, a: Context) { if (q is W) { val (c) = listOf(q); m.getCredential(c, r) } }
suspend fun a37(m: M, r: R, q: Context, a: Context) { if (q is W) { val f = { q }; m.getCredential(f(), r) } }
suspend fun a38(m: M, r: R, q: Context, a: Context) { if (q is W) { fun f() = q; m.getCredential(f(), r) } }
suspend fun a39(m: M, r: R, q: Context, a: Context) { if (q is W) { val o = object { val z = q }; m.getCredential(o.z, r) } }
suspend fun a40(m: M, r: R, a: Activity, w: W) { if (a as? W != null) m.getCredential(a, r) }
suspend fun a41(m: M, r: R, a: Activity, w: W) { if (a == null) m.getCredential(a, r) }
class Stable(val v: Context?, var act: Context?)
suspend fun a42(m: M, r: R, s: Stable, w: W) { if (s.v == null) m.getCredential((s.v ?: w).also { }, r) }
suspend fun a43(m: M, r: R, s: Stable, w: W) { if (s.act == null) m.getCredential((s.act ?: w).also { }, r) }
