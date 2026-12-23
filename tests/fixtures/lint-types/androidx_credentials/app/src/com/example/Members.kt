package com.example.members

import android.app.*
import android.content.*
import androidx.credentials.*
import kotlinx.coroutines.*

typealias M = CredentialManager
typealias R = GetCredentialRequest
typealias W = MutableContextWrapper

class F1(private val m: M, private val r: R, a: Activity) {
    val c1: Context = W(a)
        get() { runBlocking { m.getCredential(field, r) }; return field }
    var c2: Context = a
        get() { runBlocking { m.getCredential(field, r) }; return field }
        set(value) { runBlocking { m.getCredential(value, r) }; field = value }
    var c3: Context = W(a)
        set(value) { runBlocking { m.getCredential(value, r) }; runBlocking { m.getCredential(field, r) }; field = value }
    val c4 = a
        get() { runBlocking { m.getCredential(field, r) }; return field }
    var c5: Context = W(a)
        private set(x) { field = x; runBlocking { m.getCredential(field, r) } }
    suspend fun u() {
        m.getCredential(c1, r)
        m.getCredential(c2, r)
        m.getCredential(c3, r)
        m.getCredential(c4, r)
        m.getCredential(c5, r)
    }
}
class F2(private val m: M, private val r: R, context: Context) {
    private val context: Context = W(context)
    private val f = suspend { m.getCredential(context, r) }
    init { runBlocking { m.getCredential(context, r) } }
    init { runBlocking { m.getCredential(this@F2.context, r) } }
    suspend fun u() = m.getCredential(context, r)
}
class F3(private val m: M, private val r: R, context: Context = W(App2)) {
    private val context: Context = context
    private val f = suspend { m.getCredential(context, r) }
    init { runBlocking { m.getCredential(context, r) } }
    init { runBlocking { m.getCredential(this@F3.context, r) } }
    suspend fun u() = m.getCredential(context, r)
}
object App2 : Application()
interface I1 : CredentialManager { suspend fun x(a: Activity, r: R) = getCredential(a, r) }
interface I2 : CredentialManager { override suspend fun getCredential(context: Context, request: R): GetCredentialResponse; suspend fun x(a: Activity, r: R) = getCredential(a, r) }
interface I3 : CredentialManager { override suspend fun getCredential(context: Context, request: R): GetCredentialResponse = super.getCredential(context, request)
   suspend fun y(a: Activity, r: R) = super<CredentialManager>.getCredential(a, r)
   suspend fun z(a: Activity, r: CreateCredentialRequest) = createCredential(a, r)
   suspend fun w(a: Activity, r: CreateCredentialRequest) = super.createCredential(a, r) }
suspend fun i1(i: I1, a: Activity, r: R) = i.getCredential(a, r)
suspend fun i2(i: I2, a: Activity, r: R) = i.getCredential(a, r)
suspend fun <T : CredentialManager> i3(i: T, a: Activity, r: R) = i.getCredential(a, r)
suspend fun <T> i4(i: T, a: Activity, r: R) where T : I1, T : CredentialManager = i.getCredential(a, r)
suspend fun <T : I2> i5(i: T, a: Activity, r: R) = i.getCredential(a, r)
suspend fun i6(i: CredentialManager, a: Activity, r: R) { if (i is I2) i.getCredential(a, r) }
suspend fun i7(i: CredentialManager, a: Activity, r: R) { if (i is I1) i.getCredential(a, r) }
suspend fun i8(i: Any, a: Activity, r: R) { if (i is CredentialManager && i is I2) i.getCredential(a, r) }
suspend fun i9(i: CredentialManager, a: Activity, r: R) { with(i) { if (this is I2) getCredential(a, r) } }
suspend fun CredentialManager.getCredential(a: Activity, r: R, x: Int) = getCredential(a, r)
suspend fun i10(i: CredentialManager, a: Activity, r: R) { i.getCredential(a, r, 1) }
fun interface GC { suspend fun getCredential(context: Context, request: R) }
suspend fun i11(g: GC, a: Activity, r: R, m: M) { g.getCredential(a, r); val getCredential = g::getCredential; getCredential(a, r); with(m) { getCredential(a, r) } }
suspend fun i12(a: Activity, r: R, m: M) { suspend fun getCredential(context: Context, request: R) {}; getCredential(a, r); with(m) { getCredential(a, r) } }
