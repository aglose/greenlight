package com.example

import android.content.Context
import android.content.MutableContextWrapper
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest

// Lint has the field, and so its initializer, for a property whose getter is synthetic.
class Synthetic(c: Context, val m: CredentialManager, val r: GetCredentialRequest) {
    val getter: Context = MutableContextWrapper(c)
        @JvmSynthetic get
    val body: Context = MutableContextWrapper(c)
        @JvmSynthetic get() = field
    @get:JvmSynthetic val target: Context = MutableContextWrapper(c)
    @get:JvmSynthetic val raw: Context = c
    private val secret: Context = MutableContextWrapper(c)
        @JvmSynthetic get() = field
    @get:JvmName("other") val named: Context = MutableContextWrapper(c)
    val plain: Context = MutableContextWrapper(c)
    val lazily: Context by lazy { MutableContextWrapper(c) }

    suspend fun getter() { m.getCredential(getter, r) }
    suspend fun body() { m.getCredential(body, r) }
    suspend fun target() { m.getCredential(target, r) }
    suspend fun raw() { m.getCredential(raw, r) }
    suspend fun secret() { m.getCredential(secret, r) }
    suspend fun named() { m.getCredential(named, r) }
    suspend fun plain() { m.getCredential(plain, r) }
    suspend fun lazily() { m.getCredential(lazily, r) }
}
