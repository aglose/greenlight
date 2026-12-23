package com.example

import android.app.*
import android.content.*
import androidx.credentials.*

// The Java class of this package, not android.app's.
open class Host : Activity()

suspend fun parameter(m: CredentialManager, r: GetCredentialRequest, a: Activity) = m.getCredential(a, r)

suspend fun made(m: CredentialManager, r: GetCredentialRequest) = m.getCredential(Activity(), r)

suspend fun cast(m: CredentialManager, r: GetCredentialRequest, a: Any) = m.getCredential(a as Activity, r)

suspend fun elements(m: CredentialManager, r: GetCredentialRequest, all: List<Activity>) = all.forEach { m.getCredential(it, r) }

suspend fun qualified(m: CredentialManager, r: GetCredentialRequest, a: android.app.Activity) = m.getCredential(a, r)
