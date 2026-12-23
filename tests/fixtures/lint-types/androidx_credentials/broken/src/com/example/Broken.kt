package com.example

import android.app.*
import android.content.Context
import androidx.credentials.*
import androidx.fragment.app.*
import kotlinx.coroutines.runBlocking

// Code that does not compile: two star imports have a Fragment, and a `;` ends a property.

suspend fun receiver(m: CredentialManager, r: GetCredentialRequest, fr: Fragment, a: Activity) = m.getCredential(with(fr) { a }, r)

suspend fun of(m: CredentialManager, r: GetCredentialRequest, fr: Fragment, a: Activity) = m.getCredential(with(fr.requireActivity()) { a }, r)

suspend fun kept(m: CredentialManager, r: GetCredentialRequest, fr: Fragment, a: Activity) {
    val b = with(fr.requireActivity()) { a }
    m.getCredential(b, r)
}

suspend fun known(m: CredentialManager, r: GetCredentialRequest, fr: FragmentActivity, a: Activity) = m.getCredential(with(fr) { a }, r)

class Setter(val m: CredentialManager, val r: GetCredentialRequest, val a: Activity) {
    var sameLine: Any? = null; get() { runBlocking { m.getCredential(a, r) }; return field }; set(v) { runBlocking { m.getCredential(a, r) }; field = v }

    var nextLine: Any? = null
        get() { runBlocking { m.getCredential(a, r) }; return field };
        set(v) { runBlocking { m.getCredential(a, r) }; field = v }

    var right: Any? = null
        get() { runBlocking { m.getCredential(a, r) }; return field }
        set(v) { runBlocking { m.getCredential(a, r) }; field = v }
}
