package com.example

import android.app.Activity
import android.app.PendingIntent
import android.content.Context
import android.os.CancellationSignal
import androidx.credentials.*
import androidx.credentials.CredentialManager.Companion.create
import androidx.credentials.exceptions.CreateCredentialException
import androidx.credentials.exceptions.GetCredentialException
import java.util.concurrent.Executor
import kotlinx.coroutines.runBlocking

class Calls(private val manager: CredentialManager, private val a: Activity) {
    suspend fun get(r: GetCredentialRequest) { manager.getCredential(a, r) }
    suspend fun getHandle(h: PrepareGetCredentialResponse.PendingGetCredentialHandle) { manager.getCredential(a, h) }
    suspend fun create(r: CreateCredentialRequest) { manager.createCredential(a, r) }
    suspend fun createSub(r: CreatePasswordRequest) { manager.createCredential(a, r) }
    suspend fun prepare(r: GetCredentialRequest) { manager.prepareGetCredential(r) }
    suspend fun clear() { manager.clearCredentialState(ClearCredentialStateRequest()) }
    fun getAsync(r: GetCredentialRequest, e: Executor, c: CredentialManagerCallback<GetCredentialResponse, GetCredentialException>) {
        manager.getCredentialAsync(a, r, null, e, c)
        manager.getCredentialAsync(a, r, CancellationSignal(), e, c)
        manager.getCredentialAsync(
            a,
            r, null, e, c)
        manager.getCredentialAsync(request = r, context = a, cancellationSignal = null, executor = e, callback = c)
    }
    fun createAsync(r: CreateCredentialRequest, e: Executor, c: CredentialManagerCallback<CreateCredentialResponse, CreateCredentialException>) {
        manager.createCredentialAsync(a, r, null, e, c)
    }
    suspend fun named(r: GetCredentialRequest) { manager.getCredential(request = r, context = a) }
    suspend fun assigned(r: GetCredentialRequest): GetCredentialResponse { val x = manager.getCredential(a, r); return x }
    suspend fun safe(m: CredentialManager?, r: GetCredentialRequest) { m?.getCredential(a, r) }
    suspend fun asserted(m: CredentialManager?, r: GetCredentialRequest) { m!!.getCredential(a, r) }
    suspend fun created(r: GetCredentialRequest) { CredentialManager.create(a).getCredential(a, r) }
    suspend fun createdImported(r: GetCredentialRequest) { create(a).getCredential(a, r) }
    suspend fun implicit(r: GetCredentialRequest) { with(manager) { getCredential(a, r) } }
    suspend fun applied(r: GetCredentialRequest) { manager.apply { getCredential(a, r) } }
    suspend fun it(r: GetCredentialRequest) { manager.let { it.getCredential(a, r) } }
    fun blocking(r: GetCredentialRequest) = runBlocking { manager.getCredential(a, r) }
    suspend fun smart(m: Any, r: GetCredentialRequest) { if (m is CredentialManager) m.getCredential(a, r) }
    suspend fun wrongArguments(r: GetCredentialRequest) { manager.getCredential(a) }
    suspend fun wrongRequest() { manager.getCredential(a, "x") }
    suspend fun wrongOrder(r: GetCredentialRequest) { manager.getCredential(r, a) }
    suspend fun none() { manager.getCredential() }
    fun reference() = manager::createSettingsPendingIntent
    suspend fun backticks(r: GetCredentialRequest) { manager.`getCredential`(a, r) }
    @Suppress("CredManMutableContext") suspend fun suppressed(r: GetCredentialRequest) { manager.getCredential(a, r) }
    suspend fun guard(x: Any, r: GetCredentialRequest) { when (x) { is String if manager.getCredential(a, r) == x -> {} } }
    suspend fun default(r: GetCredentialRequest, x: Any = runBlocking { manager.getCredential(a, r) }) {}
    val property = runBlocking { manager.getCredential(a, GetCredentialRequest(listOf(GetPasswordOption()))) }
    suspend fun other(o: Other) { o.getCredential(a); getCredential(a) }
    suspend fun getCredential(context: Context) {}
    suspend fun sub(s: Sub, r: GetCredentialRequest) { s.getCredential(a, r) }
    suspend fun open(s: Open, r: GetCredentialRequest) { s.getCredential(a, r); s.createCredential(a, CreatePasswordRequest("", "")) }
    suspend fun <M : CredentialManager> generic(m: M, r: GetCredentialRequest) { m.getCredential(a, r) }
}

class Other { fun getCredential(context: Context) {} }

abstract class Sub : CredentialManager

abstract class Open : CredentialManager {
    override suspend fun getCredential(context: Context, request: GetCredentialRequest): GetCredentialResponse = super.getCredential(context, request)
    suspend fun own(a: Activity) { createCredential(a, CreatePasswordRequest("", "")) }
}

class Delegating(m: CredentialManager) : CredentialManager by m {
    suspend fun own(a: Activity) { createCredential(a, CreatePasswordRequest("", "")) }
}

suspend fun ofDelegating(d: Delegating, a: Activity) { d.createCredential(a, CreatePasswordRequest("", "")) }

class Arguments(private val manager: CredentialManager, private val a: Activity) {
    suspend fun unresolved() { manager.getCredential(a, nowhere) }
    suspend fun unresolvedSingle() { manager.createCredential(a, nowhere) }
    suspend fun unresolvedCall() { manager.getCredential(a, nowhere()) }
    suspend fun unresolvedNamed() { manager.getCredential(context = a, request = nowhere) }
    suspend fun wrongSingle() { manager.createCredential(a, "x") }
    suspend fun missingSingle() { manager.createCredential(a) }
    suspend fun tooMany(r: CreateCredentialRequest) { manager.createCredential(a, r, 1) }
    suspend fun nullRequest() { manager.createCredential(a, null) }
    suspend fun inline() { manager.getCredential(a, GetCredentialRequest(listOf(GetPasswordOption()))) }
    suspend fun inlineBuilt() { manager.getCredential(a, GetCredentialRequest.Builder().addCredentialOption(GetPasswordOption()).build()) }
    suspend fun inlineCreate() { manager.createCredential(a, CreatePasswordRequest("", "")) }
    suspend fun local() { val r = GetCredentialRequest(listOf(GetPasswordOption())); manager.getCredential(a, r) }
    suspend fun conditional(b: Boolean, x: GetCredentialRequest, y: GetCredentialRequest) { manager.getCredential(a, if (b) x else y) }
    suspend fun nullable(r: GetCredentialRequest?) { manager.getCredential(a, r) }
    suspend fun lambda() { manager.getCredential(a) { } }
    suspend fun caught(r: GetCredentialRequest) = try { manager.getCredential(a, r) } catch (e: GetCredentialException) { null }
}
