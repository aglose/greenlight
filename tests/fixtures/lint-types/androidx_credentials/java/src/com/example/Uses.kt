package com.example
import android.app.Activity
import android.app.Application
import android.content.*
import androidx.credentials.*
import com.java.*
class K1 : JBase() {
  suspend fun a(m: androidx.credentials.CredentialManager, r: GetCredentialRequest) {
    m.getCredential(this, r)
    m.getCredential(wrapped, r)
    m.getCredential(wrapper, r)
    m.getCredential(raw, r)
    m.getCredential(host, r)
    m.getCredential(baseContext, r)
    m.getCredential(this@K1, r)
    m.getCredential(application, r)
  }
  fun b(m: CredentialManager, r: GetCredentialRequest) { m.getCredential(this, r) }
}
class K2 : JOver() {
  suspend fun a(m: CredentialManager, r: GetCredentialRequest) {
    m.getCredential(baseContext, r)
    m.getCredential(applicationContext, r)
    m.getCredential(getBaseContext(), r)
    m.getCredential(this, r)
  }
  suspend fun b(m: CredentialManager, r: GetCredentialRequest, a: Application) { m.getCredential(a, r) }
}
open class K3 : JOver()
class K4 : K3() {
  suspend fun a(m: CredentialManager, r: GetCredentialRequest) { m.getCredential(baseContext, r); m.getCredential(applicationContext, r); m.getCredential(this, r) }
}
suspend fun k5(j: JRepo, r: GetCredentialRequest, o: JOver, k: K4, k3: K3) {
  j.manager.getCredential(j.activity, r)
  j.manager.getCredential(j.context, r)
  j.getManager().getCredential(j.getActivity(), r)
  val m = CredentialManager.create(o)
  m.getCredential(o, r); m.getCredential(o.baseContext, r); m.getCredential(k.baseContext, r); m.getCredential(k, r)
  with(o) { m.getCredential(baseContext, r) }
  with(k) { m.getCredential(baseContext, r); m.getCredential(applicationContext, r) }
  k3.apply { m.getCredential(this, r); m.getCredential(applicationContext, r) }
}
class K6 : Activity() { suspend fun a(m: CredentialManager, r: GetCredentialRequest, j: JOver) { with(j) { m.getCredential(baseContext, r); m.getCredential(applicationContext, r) } ; j.apply { m.getCredential(applicationContext, r) }; j.run { m.getCredential(getApplicationContext(), r) } } }
suspend fun plain(m: CredentialManager, r: GetCredentialRequest, a: Activity) = m.getCredential(a, r)
