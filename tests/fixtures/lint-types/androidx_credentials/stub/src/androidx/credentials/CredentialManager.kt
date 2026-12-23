package androidx.credentials

import android.content.Context

interface CredentialManager {
    fun getCredentialAsync(context: Context, request: String)
    fun createCredentialAsync(context: Context, request: String) {}
    fun getCredential(activity: Context, request: String)
    fun createCredential(request: String, context: Context? = null, context2: Context? = null)

    class Nested { fun getCredential(context: Context) {} }

    companion object { fun getCredential(context: Context) {} }
}

fun CredentialManager.getCredential(context: Context) {}
fun getCredential(context: Context) {}
