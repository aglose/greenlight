package com.example

import android.app.Activity
import android.app.Application
import android.content.Context
import android.content.ContextWrapper
import android.content.MutableContextWrapper
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest

object App : Application()

fun wrapped(c: Context) = MutableContextWrapper(c)
fun <T> listed(vararg t: T): List<T> = t.toList()

class CtorDefault(val open: Context = MutableContextWrapper(App), private val raw: Context = App, plain: Context = MutableContextWrapper(App), private val manager: CredentialManager, private val r: GetCredentialRequest) {
    private val copy: Context = plain
    suspend fun open() { manager.getCredential(open, r) }
    suspend fun openThis() { manager.getCredential(this.open, r) }
    suspend fun openOther(o: CtorDefault) { manager.getCredential(o.open, r) }
    suspend fun raw() { manager.getCredential(raw, r) }
    suspend fun copy() { manager.getCredential(copy, r) }
}

suspend fun ofCtorDefault(o: CtorDefault, m: CredentialManager, r: GetCredentialRequest) { m.getCredential(o.open, r) }

interface Screens { val context: Context; val wrapper: Context get() = MutableContextWrapper(App) }

class Shapes(private val manager: CredentialManager, private val r: GetCredentialRequest) : Screens {
    override val context: Context = MutableContextWrapper(App)
    suspend fun overriding() { manager.getCredential(context, r) }
    suspend fun ofInterface(s: Screens) { manager.getCredential(s.context, r); manager.getCredential(s.wrapper, r) }

    suspend fun labeledUse(a: Activity) { val c: Context = wrapped(a); manager.getCredential(x@ c, r) }
    suspend fun castUse(a: Activity) { val c: Context = wrapped(a); manager.getCredential(c as Context, r) }
    suspend fun letUse(a: Activity) { val c: Context = wrapped(a); c.let { manager.getCredential(it, r) } }
    suspend fun applyUse(a: Activity) { val c: Context = wrapped(a); c.apply { manager.getCredential(this, r) } }
    suspend fun safeUse(o: CtorDefault?) { manager.getCredential(o?.open ?: return, r) }
    suspend fun smartOther(c: Context, d: Context) { if (c === d && d is MutableContextWrapper) manager.getCredential(c, r) }
    suspend fun smartEqual(c: Context, d: MutableContextWrapper) { if (c == d) manager.getCredential(c, r) }
    suspend fun smartNegated(c: Context) { if (!(c is MutableContextWrapper)) return; manager.getCredential(c, r) }
    suspend fun smartFunction(c: Context) { if ((c is MutableContextWrapper).not()) return; manager.getCredential(c, r) }
    suspend fun smartVariable(c: Context) { val b = c is MutableContextWrapper; if (b) manager.getCredential(c, r) }
    suspend fun smartRequire(c: Context) { require(c is MutableContextWrapper); manager.getCredential(c, r) }
    suspend fun smartCheck(c: Context) { check(c is Activity) { "x" }; manager.getCredential(c, r) }
    suspend fun smartWhenTrue(c: Context) { when (c is MutableContextWrapper) { true -> manager.getCredential(c, r) else -> {} } }
    suspend fun smartWhenBare(c: Context) { when { c is MutableContextWrapper -> manager.getCredential(c, r) else -> manager.getCredential(c, r) } }
    suspend fun smartChain(a: Activity) { val b = a.baseContext; if (b is MutableContextWrapper) manager.getCredential(b, r) }
    suspend fun smartMember(h: Held) { if (h.context is MutableContextWrapper) manager.getCredential(h.context, r) }
    suspend fun smartMemberRaw(h: Held) { if (h.context is Activity) manager.getCredential(h.context, r) }
    suspend fun smartMemberThis() { if (this.context is MutableContextWrapper) manager.getCredential(context, r) }
    suspend fun smartContextWrapper(c: Context) { if (c is ContextWrapper) manager.getCredential(c, r) }
    suspend fun smartTwice(c: Context) { if (c is ContextWrapper && c is Runnable) manager.getCredential(c, r) }
    suspend fun smartSafeCast(c: Context) { val a = c as? MutableContextWrapper; if (a != null) manager.getCredential(c, r) }
    suspend fun smartOr(c: Context) { if (c is Activity || c is Application) manager.getCredential(c, r) }
    suspend fun smartLambda(c: Context) { listOf(1).forEach { if (c !is MutableContextWrapper) return@forEach; manager.getCredential(c, r) } }
    suspend fun assignedLater(a: Activity) { var c: Context = a; c = wrapped(a); manager.getCredential((c), r) }
    suspend fun assignedBranch(a: Activity, b: Boolean) { val c: Context; if (b) c = wrapped(a) else c = wrapped(a); manager.getCredential(c, r) }
    suspend fun assignedMixed(a: Activity, b: Boolean) { val c: Context; if (b) c = wrapped(a) else c = a; manager.getCredential(c, r) }
    suspend fun assignedParameterless(a: Activity) { var c: Context? = null; if (c == null) c = wrapped(a); manager.getCredential(c, r) }
    suspend fun elvisAssigned(w: MutableContextWrapper?) { val c = w ?: return; manager.getCredential(c, r) }
    suspend fun elvisRaw(w: Activity?) { val c = w ?: return; manager.getCredential(c, r) }
    suspend fun elvisCast(w: Context) { val c = w as? Activity ?: return; manager.getCredential(c, r) }
    suspend fun elvisCastTyped(w: Context) { val c: Context = w as? MutableContextWrapper ?: return; manager.getCredential(c, r) }
    suspend fun vararged(a: Activity) { manager.getCredential(listed(a)[0], r) }
    suspend fun nullableInitializer(w: MutableContextWrapper?) { val c: Context? = w; manager.getCredential(c, r) }
    suspend fun parameterNullable(w: Context? = MutableContextWrapper(App)) { if (w != null) manager.getCredential(w, r) }
    fun lambdaDefault() { val f: suspend (Context) -> Unit = { c -> manager.getCredential(c, r) }; println(f) }
    suspend fun shadowed(c: Context) { val c: Context = wrapped(c); manager.getCredential(c, r) }
    suspend fun nestedCall(a: Activity) { manager.getCredential(wrapped(a).baseContext, r) }
    suspend fun ownThis(c: Screen) { with(c) { manager.getCredential(this@with, r) } }
    suspend fun indexed(m: Map<String, Context>) { manager.getCredential(m["a"]!!, r); manager.getCredential(m.getValue("a"), r) }
    suspend fun array(m: Array<Context>) { manager.getCredential(m[0], r) }
    suspend fun invoked(f: () -> Activity) { manager.getCredential(f(), r) }
    suspend fun nestedClass(n: Outer.Inner) { manager.getCredential(n, r) }
    suspend fun commented(a: Activity) { manager.getCredential(/* c */ a, r) }
    suspend fun returnThis(a: Activity) { manager.getCredential(a.also { println(it) }, r) }
}

class Held(val context: Context)

class Outer { class Inner : ContextWrapper(App) }

class Screen : Activity()

val overridden = object : Screens { override val context: Context = App }
suspend fun ofObject(m: CredentialManager, r: GetCredentialRequest) { m.getCredential(overridden.context, r) }
enum class E { A; val context: Context = MutableContextWrapper(App) }
suspend fun ofEnum(m: CredentialManager, r: GetCredentialRequest) { m.getCredential(E.A.context, r) }
