package com.example

import android.app.Activity
import android.app.Application
import android.app.Dialog
import android.app.Service
import android.content.Context
import android.content.ContextWrapper
import android.content.MutableContextWrapper
import android.view.View
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest

typealias Ctx = Activity
typealias Mutable = MutableContextWrapper

class SubWrapper(base: Context) : MutableContextWrapper(base)
open class MyActivity : Activity()
object App : Application()
class Box<T>(val value: T)

fun make(): Context = App
fun makeWrapper() = MutableContextWrapper(App)
fun <T> same(t: T): T = t

class Screen(private val manager: CredentialManager, private val r: GetCredentialRequest) : Activity() {
    suspend fun self() { manager.getCredential(this, r) }
    suspend fun labeledSelf() { listOf(1).forEach { manager.getCredential(this@Screen, r) } }
    suspend fun app() { manager.getCredential(applicationContext, r) }
    suspend fun appCall() { manager.getCredential(getApplicationContext(), r) }
    suspend fun appQualified() { manager.getCredential(this.applicationContext, r) }
    suspend fun base() { manager.getCredential(baseContext, r) }
    suspend fun applied(a: Activity) { a.apply { manager.getCredential(this, r) } }

    inner class Part {
        suspend fun outer() { manager.getCredential(this@Screen, r) }
    }
}

abstract class Work : Service() {
    suspend fun self(manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(this, r) }
}

class Mine(c: Context) : MutableContextWrapper(c) {
    suspend fun self(manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(this, r) }
    suspend fun base(manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(baseContext, r) }
}

class Types(private val manager: CredentialManager, private val r: GetCredentialRequest) {
    suspend fun context(c: Context) { manager.getCredential(c, r) }
    suspend fun activity(c: Activity) { manager.getCredential(c, r) }
    suspend fun aliased(c: Ctx) { manager.getCredential(c, r) }
    suspend fun own(c: MyActivity) { manager.getCredential(c, r) }
    suspend fun wrapper(c: ContextWrapper) { manager.getCredential(c, r) }
    suspend fun mutable(c: MutableContextWrapper) { manager.getCredential(c, r) }
    suspend fun mutableAliased(c: Mutable) { manager.getCredential(c, r) }
    suspend fun subWrapper(c: SubWrapper) { manager.getCredential(c, r) }
    suspend fun nullable(c: Activity?) { manager.getCredential(c!!, r) }
    suspend fun nullableWrapper(c: MutableContextWrapper?) { manager.getCredential(c!!, r) }
    suspend fun nullableWrong(c: Activity?) { manager.getCredential(c, r) }
    suspend fun <T : Context> generic(c: T) { manager.getCredential(c, r) }
    suspend fun <T : Activity> genericActivity(c: T) { manager.getCredential(c, r) }
    suspend fun <T : MutableContextWrapper> genericWrapper(c: T) { manager.getCredential(c, r) }
    suspend fun <T> genericWhere(c: T) where T : Context, T : Runnable { manager.getCredential(c, r) }
    suspend fun singleton() { manager.getCredential(App, r) }
    suspend fun made() { manager.getCredential(MutableContextWrapper(App), r) }
    suspend fun madeRaw() { manager.getCredential(MyActivity(), r) }
    suspend fun madeWrapper() { manager.getCredential(ContextWrapper(App), r) }
    suspend fun function() { manager.getCredential(make(), r) }
    suspend fun functionWrapper() { manager.getCredential(makeWrapper(), r) }
    suspend fun functionGeneric() { manager.getCredential(same(App), r) }
    suspend fun functionGenericWrapper(w: MutableContextWrapper) { manager.getCredential(same(w), r) }
    suspend fun view(v: View) { manager.getCredential(v.context, r) }
    suspend fun viewCall(v: View) { manager.getCredential(v.getContext(), r) }
    suspend fun dialog(d: Dialog) { manager.getCredential(d.context, r) }
    suspend fun safeView(v: View?) { manager.getCredential(v?.context!!, r) }
    suspend fun boxed(b: Box<Activity>) { manager.getCredential(b.value, r) }
    suspend fun boxedWrapper(b: Box<MutableContextWrapper>) { manager.getCredential(b.value, r) }
    suspend fun boxedOut(b: Box<out Activity>) { manager.getCredential(b.value, r) }
    suspend fun boxedIn(b: Box<in Activity>) { manager.getCredential(b.value as Context, r) }
    suspend fun element(l: List<Activity>) { manager.getCredential(l[0], r) }
    suspend fun first(l: List<Activity>) { manager.getCredential(l.first(), r) }
    suspend fun parenthesized(c: Activity) { manager.getCredential((c), r) }
    suspend fun parenthesizedWrapper(c: MutableContextWrapper) { manager.getCredential((c), r) }
    suspend fun annotated(c: Activity) { manager.getCredential(@Suppress("x") c, r) }
    suspend fun labeled(c: Activity) { manager.getCredential(a@ c, r) }
    suspend fun cast(c: Context) { manager.getCredential(c as Activity, r) }
    suspend fun castWrapper(c: Context) { manager.getCredential(c as MutableContextWrapper, r) }
    suspend fun castUp(c: MutableContextWrapper) { manager.getCredential(c as Context, r) }
    suspend fun safeCast(c: Context) { manager.getCredential((c as? Activity)!!, r) }
    suspend fun conditional(b: Boolean, c: Activity) { manager.getCredential(if (b) c else App, r) }
    suspend fun conditionalSame(b: Boolean, c: Activity) { manager.getCredential(if (b) c else MyActivity(), r) }
    suspend fun conditionalWrapper(b: Boolean, c: MutableContextWrapper) { manager.getCredential(if (b) c else SubWrapper(c), r) }
    suspend fun conditionalMixed(b: Boolean, c: MutableContextWrapper) { manager.getCredential(if (b) c else App, r) }
    suspend fun whenValue(b: Int, c: Activity) { manager.getCredential(when (b) { 1 -> c else -> MyActivity() }, r) }
    suspend fun elvis(c: Activity?) { manager.getCredential(c ?: App, r) }
    suspend fun elvisReturn(c: Activity?) { manager.getCredential(c ?: return, r) }
    suspend fun elvisWrapper(c: MutableContextWrapper?) { manager.getCredential(c ?: return, r) }
    suspend fun run(c: Activity) { manager.getCredential(run { c }, r) }
    suspend fun anonymous() { manager.getCredential(object : ContextWrapper(App) {}, r) }
    suspend fun anonymousWrapper() { manager.getCredential(object : MutableContextWrapper(App) {}, r) }
    suspend fun lambdaParameter(c: Activity) { c.let { manager.getCredential(it, r) } }
    suspend fun lambdaParameterNamed(c: Activity) { c.let { a -> manager.getCredential(a, r) } }
    suspend fun lambdaParameterWrapper(c: MutableContextWrapper) { c.let { manager.getCredential(it, r) } }
    suspend fun tried(c: Activity) { manager.getCredential(try { c } catch (e: Exception) { c }, r) }
    suspend fun thrown() { manager.getCredential(throw Exception(), r) }
    suspend fun nothing() { manager.getCredential(null!!, r) }
    suspend fun nullLiteral() { manager.getCredential(null, r) }
    suspend fun wrongType() { manager.getCredential("x", r) }
    suspend fun unresolved() { manager.getCredential(nowhere, r) }

    suspend fun smartCast(c: Context) { if (c is Activity) manager.getCredential(c, r) }
    suspend fun smartCastWrapper(c: Context) { if (c is MutableContextWrapper) manager.getCredential(c, r) }
    suspend fun smartCastReturn(c: Context) { if (c !is Activity) return; manager.getCredential(c, r) }
    suspend fun smartCastAs(c: Context) { c as Activity; manager.getCredential(c, r) }
    suspend fun smartCastAny(c: Any) { if (c is Activity) manager.getCredential(c, r) }
    suspend fun smartCastAnyWrapper(c: Any) { if (c is MutableContextWrapper) manager.getCredential(c, r) }
    suspend fun smartCastNull(c: Activity?) { if (c != null) manager.getCredential(c, r) }
    suspend fun smartCastWhen(c: Context) { when (c) { is Activity -> manager.getCredential(c, r) else -> manager.getCredential(c, r) } }
    suspend fun smartCastUp(c: Activity) { if (c is Context) manager.getCredential(c, r) }
    suspend fun smartCastInterface(c: Context) { if (c is Runnable) manager.getCredential(c, r) }
    suspend fun smartCastParenthesized(c: Context) { if (c is Activity) manager.getCredential((c), r) }
}

suspend fun Activity.extension(manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(this, r) }
suspend fun Context.extensionSmart(manager: CredentialManager, r: GetCredentialRequest) { if (this is Activity) manager.getCredential(this, r) }
suspend fun Context.extensionSmartWrapper(manager: CredentialManager, r: GetCredentialRequest) { if (this is MutableContextWrapper) manager.getCredential(this, r) }
suspend fun MutableContextWrapper.extensionWrapper(manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(this, r) }

class Holder<T : Activity>(private val t: T, private val manager: CredentialManager) {
    suspend fun member(r: GetCredentialRequest) { manager.getCredential(t, r) }
}

suspend fun local(manager: CredentialManager, r: GetCredentialRequest) {
    class Here : ContextWrapper(App)
    class HereWrapper : MutableContextWrapper(App)
    manager.getCredential(Here(), r)
    manager.getCredential(HereWrapper(), r)
}
