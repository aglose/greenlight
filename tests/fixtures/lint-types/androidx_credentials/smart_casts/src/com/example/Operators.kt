package com.example.operators

import android.content.*
import androidx.credentials.*

typealias M = CredentialManager
typealias R = GetCredentialRequest
typealias W = MutableContextWrapper
operator fun Context.plus(o: Context): W = W(this)
operator fun Context.inc(): W = W(this)
operator fun Context.dec(): Context = W(this)

suspend fun b1(m: M, r: R, a: Context) { var c: Context; c = a; c += a; m.getCredential(c, r) }
suspend fun b2(m: M, r: R, a: Context) { var c: Context; c = a; c++; m.getCredential(c, r) }
suspend fun b3(m: M, r: R, a: Context) { var c: Context; c = a; ++c; m.getCredential(c, r) }
suspend fun b4(m: M, r: R, a: Context) { var c: Context; c = a; c--; m.getCredential(c, r) }
suspend fun b5(m: M, r: R, a: Context) { lateinit var c: Context; c = a; m.getCredential(c, r) }
suspend fun b6(m: M, r: R, a: Context, n: Int) { var k = n; k++; k += 2; m.getCredential(a, r) }
suspend fun b7(m: M, r: R, a: Context, n: String?) { var k = n; k = if (k == null) "" else k; m.getCredential(a, r) }
suspend fun b8(m: M, r: R, a: Context, w: W?) { if (a == (w ?: W(a))) m.getCredential(a, r) }
suspend fun b9(m: M, r: R, a: Context, w: W) { if (a == w) m.getCredential(a, r) }
suspend fun b10(m: M, r: R, a: Context, w: W) { if (a === w) m.getCredential(a, r) }
suspend fun b11(m: M, r: R, a: Context, w: W) { if (a !== w) return; m.getCredential(a, r) }
suspend fun b12(m: M, r: R, a: Context, w: W) { if (a === (w + w)) m.getCredential(a, r) }
suspend fun b13(m: M, r: R, a: Context, w: W) { if ((w + w) === a) m.getCredential(a, r) }
suspend fun b14(m: M, r: R, a: Context, w: W) { when (a) { w -> m.getCredential(a, r) } }
suspend fun b15(m: M, r: R, a: Context, w: W) { when (a) { w + w -> m.getCredential(a, r) } }
suspend fun b16(m: M, r: R, a: Context, w: W?) { when (a) { w ?: W(a) -> m.getCredential(a, r) } }
