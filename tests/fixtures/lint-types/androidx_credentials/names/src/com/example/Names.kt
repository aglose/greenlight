package com.example

import android.app.Activity
import android.content.Context
import android.content.MutableContextWrapper
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest

open class `Main Test` : Activity() { class Nested : Activity() }
class `Main$Test` : Activity()
class `main-test` : Activity()
class `1st` : Activity()
class `object` : Activity()
class Écran : Activity()
class Sub : `Main Test`()

class Names(private val manager: CredentialManager, private val r: GetCredentialRequest) {
    suspend fun space(a: `Main Test`) { manager.getCredential(a, r) }
    suspend fun dollar(a: `Main$Test`) { manager.getCredential(a, r) }
    suspend fun dash(a: `main-test`) { manager.getCredential(a, r) }
    suspend fun digit(a: `1st`) { manager.getCredential(a, r) }
    suspend fun keyword(a: `object`) { manager.getCredential(a, r) }
    suspend fun accent(a: Écran) { manager.getCredential(a, r) }
    suspend fun nested(a: `Main Test`.Nested) { manager.getCredential(a, r) }
    suspend fun extended(a: Sub) { manager.getCredential(a, r) }
    suspend fun made() { manager.getCredential(`Main Test`(), r) }
    suspend fun typed() { val c: Context = `Main Test`(); manager.getCredential(c, r) }
    suspend fun `in a test`(`the context`: Context) { manager.getCredential(`the context`, r) }
}

// What the argument itself asks for.
class Inside(private val manager: CredentialManager, private val r: GetCredentialRequest) {
    suspend fun isNull(c: Context?, a: Activity) { manager.getCredential(run { if (c == null) run { c!! } else a }, r) }
    suspend fun isNotNull(c: Context?, a: Activity) { manager.getCredential(run { if (c != null) run { c } else a }, r) }
    suspend fun cast(c: Context) { manager.getCredential((c as MutableContextWrapper).let { c }, r) }
    suspend fun castReceiver(c: Context) { manager.getCredential((c as Activity).baseContext, r) }
    suspend fun returns(a: Activity) { manager.getCredential(a.let { return }, r) }
    suspend fun returnsTyped(a: Activity) { val c: Context = a.let { return }; manager.getCredential(c, r) }
    suspend fun returnsSometimes(a: Activity?) { manager.getCredential(a.let { it ?: return }, r) }
    suspend fun aliased(a: Activity) { val c: Context = a; if (c is MutableContextWrapper) manager.getCredential(a, r) }
    suspend fun aliasedLater(a: Activity) { val c: Context; c = a; if (c is MutableContextWrapper) manager.getCredential(a, r) }
    suspend fun aliasedUnchecked(a: Activity) { val c: Context = a; println(c); manager.getCredential(a, r) }
    suspend fun nullBranch(c: Context) { when (c) { !is Activity -> { } null -> { c as Context; manager.getCredential(c, r) } } }
    suspend fun equalToNull(c: Context?, a: Activity) { if (c != null) return; if (c == a) { val b: Context; b = a; manager.getCredential(b, r) } }
}
