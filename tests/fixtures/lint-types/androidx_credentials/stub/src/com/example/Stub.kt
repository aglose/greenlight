package com.example

import android.app.Activity
import androidx.credentials.CredentialManager
import androidx.credentials.getCredential

fun member(m: CredentialManager, a: Activity) { m.getCredentialAsync(a, "") }
fun memberBody(m: CredentialManager, a: Activity) { m.createCredentialAsync(a, "") }
fun otherName(m: CredentialManager, a: Activity) { m.getCredential(a, "") }
fun second(m: CredentialManager, a: Activity) { m.createCredential("", a) }
fun secondNamed(m: CredentialManager, a: Activity) { m.createCredential("", context2 = a) }
fun omitted(m: CredentialManager) { m.createCredential("") }
fun nested(a: Activity) { CredentialManager.Nested().getCredential(a) }
fun companion(a: Activity) { CredentialManager.getCredential(a) }
fun extension(m: CredentialManager, a: Activity) { m.getCredential(a) }
fun topLevel(a: Activity) { getCredential(a) }
