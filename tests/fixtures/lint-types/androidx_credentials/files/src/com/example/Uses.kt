package com.example

import android.app.Activity
import android.app.Application
import android.app.Service
import android.content.Context
import android.content.MutableContextWrapper
import android.os.Bundle
import android.view.View
import androidx.credentials.CreatePasswordRequest
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest
import com.other.App
import com.other.Asker
import com.other.Holder
import com.other.Host
import com.other.MyManager
import com.other.MyWrapper
import com.other.Plain
import com.other.Wrapped
import com.other.conditional
import com.other.top
import com.other.topField
import com.other.topFieldRaw
import com.other.topInferred
import com.other.topRaw
import com.other.wrap
import com.other.wrapInferred

class Uses(private val h: Holder, private val a: Activity, manager: CredentialManager, r: GetCredentialRequest) : Asker(manager, r) {
    suspend fun ctor() { manager.getCredential(h.context, r) }
    suspend fun ctorOpen() { manager.getCredential(h.open, r) }
    suspend fun ctorPlain() { manager.getCredential(h.plain, r) }
    suspend fun property() { manager.getCredential(h.property, r) }
    suspend fun inferred() { manager.getCredential(h.inferred, r) }
    suspend fun raw() { manager.getCredential(h.raw, r) }
    suspend fun field() { manager.getCredential(h.field, r) }
    suspend fun fieldRaw() { manager.getCredential(h.fieldRaw, r) }
    suspend fun set() { manager.getCredential(h.set, r) }
    suspend fun late() { manager.getCredential(h.late, r) }
    suspend fun shared() { manager.getCredential(Holder.shared, r) }
    suspend fun exposed() { manager.getCredential(Holder.exposed, r) }
    suspend fun static() { manager.getCredential(Holder.static, r) }
    suspend fun topOther() { manager.getCredential(top, r) }
    suspend fun topOtherInferred() { manager.getCredential(topInferred, r) }
    suspend fun topOtherRaw() { manager.getCredential(topRaw, r) }
    suspend fun topOtherField() { manager.getCredential(topField, r) }
    suspend fun topOtherFieldRaw() { manager.getCredential(topFieldRaw, r) }
    suspend fun called() { manager.getCredential(wrap(a), r) }
    suspend fun calledInferred() { manager.getCredential(wrapInferred(a), r) }
    suspend fun calledConditional() { manager.getCredential(conditional(a, true), r) }
    suspend fun own() { manager.getCredential(MyWrapper(a), r) }
    suspend fun alias() { manager.getCredential(Wrapped(a), r) }
    suspend fun mine(m: MyManager) { m.getCredential(a, r) }
    suspend fun host(host: Host) { manager.getCredential(host.context, r) }
    suspend fun scoped() { a.run { manager.getCredential(this, r) } }
    suspend fun scopedWrapped() { MutableContextWrapper(a).run { manager.getCredential(this, r) } }
    suspend fun appliedValue() { manager.getCredential(MutableContextWrapper(a).apply { baseContext = a }, r) }
    suspend fun alsoValue() { manager.getCredential(MutableContextWrapper(a).also { it.baseContext = a }, r) }
    suspend fun letValue() { manager.getCredential(a.let { MutableContextWrapper(it) }, r) }
    suspend fun letVariable() { val c = a.let { MutableContextWrapper(it) }; manager.getCredential(c, r) }
    suspend fun mapped(l: List<Context>) { l.map { MutableContextWrapper(it) }.forEach { manager.getCredential(it, r) } }
    suspend fun mappedRaw(l: List<Activity>) { l.forEach { manager.getCredential(it, r) } }
    suspend fun mappedNamed(l: List<Activity>) { l.forEach { c -> manager.getCredential(c, r) } }
    suspend fun looped(l: List<Activity>) { for (c in l) manager.getCredential(c, r) }
    suspend fun shadowed(c: Context = MutableContextWrapper(App)) { listOf(a).forEach { c -> manager.getCredential(c, r) } }
    suspend fun shadowedLocal() { val c: Context = a; run { val c: Context = MutableContextWrapper(a); manager.getCredential(c, r) } }
    suspend fun view(v: View) { val c = v.context; manager.getCredential(c, r) }
    suspend fun viewDirect(v: View) { manager.getCredential(v.context, r) }
    suspend fun viewCast(v: View) { val c = v.context as Activity; manager.getCredential(c, r) }
    suspend fun viewSafe(v: View?) { val c = v?.context ?: return; manager.getCredential(c, r) }
    suspend fun early(c: Context) { if (c !is MutableContextWrapper) return; manager.getCredential(c, r) }
    suspend fun earlyRaw(c: Context) { if (c is MutableContextWrapper) return; manager.getCredential(c, r) }
    suspend fun ensured(c: Context) { val w = c as? MutableContextWrapper ?: MutableContextWrapper(c); manager.getCredential(w, r) }
    suspend fun ensuredTyped(c: Context) { val w: Context = c as? MutableContextWrapper ?: MutableContextWrapper(c); manager.getCredential(w, r) }
    suspend fun cast(c: Context) { c as MutableContextWrapper; manager.getCredential(c, r) }
    suspend fun checked(c: Context) { check(c is MutableContextWrapper); manager.getCredential(c, r) }
    suspend fun wrapperOf(o: Any) { if (o is Activity) manager.getCredential(o, r) }
    suspend fun reassigned() { var c: Context = a; c = MutableContextWrapper(a); manager.getCredential(c, r) }
    suspend fun reassignedRaw() { var c: Context = MutableContextWrapper(a); c = a; manager.getCredential(c, r) }
    suspend fun reassignedInferred() { var c = a as Context; c = MutableContextWrapper(a); manager.getCredential(c, r) }
    suspend fun assignedParameter(c: Context) { var x: Context = c; x = wrapInferred(c); manager.getCredential(x, r) }
}

class Sub(c: Context, w: Wrapped) : Plain(c, w) {
    suspend fun inherited(manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(context, r) }
    suspend fun inheritedWrapper(manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(wrapper, r) }
}

class Main : Activity() {
    private val manager by lazy { CredentialManager.create(this) }
    private val wrapper by lazy { MutableContextWrapper(this) }
    private val field = MutableContextWrapper(this)
    private var maybe: MutableContextWrapper? = null
    override fun onCreate(b: Bundle?) { maybe = MutableContextWrapper(this) }
    suspend fun self() { manager.createCredential(this, CreatePasswordRequest("", "")) }
    suspend fun labeled() { manager.createCredential(this@Main, CreatePasswordRequest("", "")) }
    suspend fun wrapped() { manager.createCredential(wrapper, CreatePasswordRequest("", "")) }
    suspend fun fields() { manager.createCredential(field, CreatePasswordRequest("", "")) }
    suspend fun maybe() { manager.createCredential(maybe ?: return, CreatePasswordRequest("", "")) }
    suspend fun maybeThis() { manager.createCredential(maybe ?: this, CreatePasswordRequest("", "")) }
    suspend fun app() { manager.createCredential(application, CreatePasswordRequest("", "")) }
    suspend fun appContext() { manager.createCredential(applicationContext, CreatePasswordRequest("", "")) }
}

class MyApp : Application() {
    suspend fun self() { CredentialManager.create(this).createCredential(this, CreatePasswordRequest("", "")) }
}

abstract class MyService : Service() {
    suspend fun self() { CredentialManager.create(this).createCredential(context = this, request = CreatePasswordRequest("", "")) }
    suspend fun swapped() { CredentialManager.create(this).createCredential(request = CreatePasswordRequest("", ""), context = this) }
}

class Login : Activity() {
    private lateinit var manager: CredentialManager
    private lateinit var wrapper: MutableContextWrapper
    override fun onCreate(b: Bundle?) { manager = CredentialManager.create(this); wrapper = MutableContextWrapper(this) }
    suspend fun self() { manager.createCredential(this, CreatePasswordRequest("", "")) }
    suspend fun labeled() { manager.createCredential(this@Login, CreatePasswordRequest("", "")) }
    suspend fun wrapped() { manager.createCredential(wrapper, CreatePasswordRequest("", "")) }
    suspend fun app() { manager.createCredential(application, CreatePasswordRequest("", "")) }
    suspend fun appContext() { manager.createCredential(applicationContext, CreatePasswordRequest("", "")) }
}

class Repository(private val context: Context) {
    private val manager = CredentialManager.create(context)
    private val wrapper = MutableContextWrapper(context)
    suspend fun raw(r: GetCredentialRequest) = manager.getCredential(context, r)
    suspend fun wrapped(r: GetCredentialRequest) = manager.getCredential(wrapper, r)
    suspend fun passed(activity: Activity) = manager.getCredential(context = activity, request = GetCredentialRequest(listOf()))
}
