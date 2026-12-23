package com.example.invoked

import android.app.Activity
import android.content.Context
import android.content.MutableContextWrapper
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest
import androidx.lifecycle.*
import java.util.concurrent.atomic.*

operator fun Context.invoke() = MutableContextWrapper(this)

// `first()` is the property `first`, of `getFirst()`, and `invoke`.
suspend fun getter(a: java.util.ArrayDeque<Activity>, manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(a.first(), r) }
suspend fun implicit(a: java.util.ArrayDeque<Activity>, manager: CredentialManager, r: GetCredentialRequest) { with(a) { manager.getCredential(first(), r) } }
suspend fun function(a: java.util.ArrayDeque<Activity>, manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(a.pop(), r) }
suspend fun list(a: List<Activity>, manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(a.first(), r) }

// androidx.lifecycle has a class of that name too.
suspend fun twoImports(a: Activity, manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(AtomicReference(a).get(), r) }
suspend fun qualified(a: Activity, manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(java.util.concurrent.atomic.AtomicReference(a).get(), r) }
