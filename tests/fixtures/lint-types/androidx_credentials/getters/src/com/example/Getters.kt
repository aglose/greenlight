package com.example

import android.app.Activity
import android.app.Application
import android.content.Context
import android.content.ContextWrapper
import android.content.MutableContextWrapper
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest
import androidx.fragment.app.Fragment
import androidx.fragment.app.FragmentActivity

open class Over(c: Context) : ContextWrapper(c) {
    override fun getBaseContext(): MutableContextWrapper = MutableContextWrapper(super.getBaseContext())
    override fun getApplicationContext() = MutableContextWrapper(super.getApplicationContext())
}
class Over2(c: Context) : Over(c) {
    suspend fun x(m: CredentialManager, r: GetCredentialRequest) {
        m.getCredential(baseContext, r)
        m.getCredential(applicationContext, r)
        m.getCredential(this.applicationContext, r)
        m.getCredential(getApplicationContext(), r)
        m.getCredential(getBaseContext(), r)
    }
}
suspend fun o(m: CredentialManager, r: GetCredentialRequest, o: Over2, p: Over) {
    m.getCredential(o.baseContext, r)
    m.getCredential(p.applicationContext, r)
    o.apply { m.getCredential(baseContext, r) }
    with(p) { m.getCredential(applicationContext, r) }
    o.baseContext.let { m.getCredential(it, r) }
    val a = object : Activity() {
        override fun getBaseContext(): MutableContextWrapper = TODO()
        suspend fun y() { m.getCredential(baseContext, r) }
        suspend fun z() { m.getCredential(this.baseContext, r) }
        suspend fun w() { m.getCredential(applicationContext, r) }
        suspend fun v() { m.getCredential(this, r) }
    }
    m.getCredential(a.baseContext, r)
    m.getCredential(a, r)
}
class Frag(private val m: CredentialManager, private val r: GetCredentialRequest) : Fragment() {
    private val safeContext get() = requireContext()
    private val act by lazy { requireActivity() }
    private val mw by lazy { MutableContextWrapper(requireContext()) }
    suspend fun a() { m.getCredential(requireContext(), r) }
    suspend fun b() { m.getCredential(requireActivity(), r) }
    suspend fun c() { m.getCredential(context!!, r) }
    suspend fun d() { m.getCredential(activity!!, r) }
    suspend fun e() { m.getCredential(context ?: return, r) }
    suspend fun f() { val c = context ?: return; m.getCredential(c, r) }
    suspend fun g() { context?.let { m.getCredential(it, r) } }
    suspend fun h() { activity?.let { act -> m.getCredential(act, r) } }
    suspend fun i() { m.getCredential(safeContext, r) }
    suspend fun j() { m.getCredential(act, r) }
    suspend fun k() { m.getCredential(mw, r) }
    suspend fun l() { m.getCredential(requireActivity() as FragmentActivity, r) }
    suspend fun n() { m.getCredential(view!!.context, r) }
    suspend fun o() { m.getCredential(requireView().context, r) }
    suspend fun p() { val c: Context = MutableContextWrapper(context); m.getCredential(c, r) }
    suspend fun q() { m.getCredential(this.context!!, r) }
    suspend fun s() { m.getCredential(requireActivity().applicationContext, r) }
    suspend fun t() { m.getCredential(requireActivity().application, r) }
}
class CtxFrag : Fragment() {
    override fun getContext(): MutableContextWrapper? = null
    suspend fun c(m: CredentialManager, r: GetCredentialRequest) { m.getCredential(context!!, r) }
    suspend fun d(m: CredentialManager, r: GetCredentialRequest) { val c = context; m.getCredential(c!!, r) }
    suspend fun e(m: CredentialManager, r: GetCredentialRequest) { val c = context ?: return; m.getCredential(c, r) }
}
