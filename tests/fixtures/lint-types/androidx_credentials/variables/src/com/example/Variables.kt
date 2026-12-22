package com.example

import android.app.Activity
import android.app.Application
import android.content.Context
import android.content.ContextWrapper
import android.content.MutableContextWrapper
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest

object App : Application() {
    @JvmField val field: Context = MutableContextWrapper(this)
    val property: Context = MutableContextWrapper(this)
    private val hidden: Context = MutableContextWrapper(this)
    @JvmField val raw: Context = Activity()
    @JvmField val none: Context? = null
    suspend fun own(manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(hidden, r) }
    suspend fun ownThis(manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(this.hidden, r) }
}

val top: Context = MutableContextWrapper(App)
private val topPrivate: Context = MutableContextWrapper(App)
private val topRaw: Context = Activity()
fun wrap(c: Context): Context = MutableContextWrapper(c)
fun wrapped(c: Context) = MutableContextWrapper(c)

class Locals(private val manager: CredentialManager, private val r: GetCredentialRequest) {
    suspend fun typed(a: Activity) { val c: Context = MutableContextWrapper(a); manager.getCredential(c, r) }
    suspend fun typedRaw(a: Activity) { val c: Context = a; manager.getCredential(c, r) }
    suspend fun typedFunction(a: Activity) { val c: Context = wrap(a); manager.getCredential(c, r) }
    suspend fun typedFunctionWrapper(a: Activity) { val c: Context = wrapped(a); manager.getCredential(c, r) }
    suspend fun narrowed(a: MutableContextWrapper) { val c: Context = a; manager.getCredential(c, r) }
    suspend fun inferred(a: Activity) { val c = a; manager.getCredential(c, r) }
    suspend fun inferredWrapper(a: Activity) { val c = MutableContextWrapper(a); manager.getCredential(c, r) }
    suspend fun chained(a: Activity) { val w: Context = MutableContextWrapper(a); val c: Context = w; manager.getCredential(c, r) }
    suspend fun chainedUntyped(a: Activity) { val w: Context = MutableContextWrapper(a); val c = w; manager.getCredential(c, r) }
    suspend fun reassigned(a: Activity) { var c: Context = MutableContextWrapper(a); c = a; manager.getCredential(c, r) }
    suspend fun reassignedWrapper(a: Activity) { var c: Context = a; c = MutableContextWrapper(a); manager.getCredential(c, r) }
    suspend fun late(a: Activity) { val c: Context; c = MutableContextWrapper(a); manager.getCredential(c, r) }
    suspend fun lateRaw(a: Activity) { val c: Context; c = a; manager.getCredential(c, r) }
    suspend fun lateinitVar(a: Activity) { lateinit var c: Context; c = MutableContextWrapper(a); manager.getCredential(c, r) }
    suspend fun nullFirst(a: Activity) { var c: Context? = null; c = a; manager.getCredential(c, r) }
    suspend fun nullFirstAsserted(a: Activity) { var c: Context? = null; c = a; manager.getCredential(c!!, r) }
    suspend fun nullFirstWrapper(a: Activity) { var c: MutableContextWrapper? = null; c = wrapped(a); manager.getCredential(c, r) }
    suspend fun parenthesized(a: Activity) { val c: Context = MutableContextWrapper(a); manager.getCredential((c), r) }
    suspend fun initializerParenthesized(a: Activity) { val c: Context = (MutableContextWrapper(a)); manager.getCredential(c, r) }
    suspend fun asserted(a: Activity) { val c: Context? = MutableContextWrapper(a); manager.getCredential(c!!, r) }
    suspend fun delegated(a: Activity) { val c by lazy { MutableContextWrapper(a) }; manager.getCredential(c, r) }
    suspend fun delegatedRaw(a: Activity) { val c by lazy { a }; manager.getCredential(c, r) }
    suspend fun conditional(a: Activity, b: Boolean) { val c: Context = if (b) MutableContextWrapper(a) else a; manager.getCredential(c, r) }
    suspend fun conditionalWrapper(a: Activity, b: Boolean) { val c: Context = if (b) MutableContextWrapper(a) else wrapped(a); manager.getCredential(c, r) }
    suspend fun conditionalBlock(a: Activity, b: Boolean) { val c: Context = if (b) { println(); wrapped(a) } else { wrapped(a) }; manager.getCredential(c, r) }
    suspend fun whenValue(a: Activity, b: Int) { val c: Context = when (b) { 1 -> wrapped(a) else -> a }; manager.getCredential(c, r) }
    suspend fun elvis(a: Activity, w: MutableContextWrapper?) { val c: Context = w ?: a; manager.getCredential(c, r) }
    suspend fun elvisWrapper(a: Activity, w: MutableContextWrapper?) { val c: Context = w ?: wrapped(a); manager.getCredential(c, r) }
    suspend fun scoped(a: Activity) { val c: Context = wrapped(a).apply { println() }; manager.getCredential(c, r) }
    suspend fun scopedAlso(a: Activity) { val c: Context = a.let { wrapped(it) }; manager.getCredential(c, r) }
    suspend fun castUp(a: Activity) { val c = MutableContextWrapper(a) as Context; manager.getCredential(c, r) }
    suspend fun castDown(a: Context) { val c: Context = a as Activity; manager.getCredential(c, r) }
    suspend fun anonymous(a: Activity) { val c: Context = object : ContextWrapper(a) {}; manager.getCredential(c, r) }
    suspend fun anonymousUntyped(a: Activity) { val c = object : ContextWrapper(a) {}; manager.getCredential(c, r) }
    suspend fun anonymousWrapper(a: Activity) { val c: Context = object : MutableContextWrapper(a) {}; manager.getCredential(c, r) }
    suspend fun singleton() { val c: Context = App; manager.getCredential(c, r) }
    suspend fun smartInitializer(a: Context) { if (a is Activity) { val c: Context = a; manager.getCredential(c, r) } }
    suspend fun smartInitializerWrapper(a: Context) { if (a is MutableContextWrapper) { val c: Context = a; manager.getCredential(c, r) } }
    suspend fun loop(l: List<Context>) { for (c in l) manager.getCredential(c, r) }
    suspend fun loopWrapper(l: List<MutableContextWrapper>) { for (c in l) manager.getCredential(c, r) }
    suspend fun destructured(p: Pair<Activity, MutableContextWrapper>) { val (a, w) = p; manager.getCredential(a, r); manager.getCredential(w, r) }
    suspend fun parameterDefault(c: Context = MutableContextWrapper(App)) { manager.getCredential(c, r) }
    suspend fun parameterDefaultRaw(c: Context = App) { manager.getCredential(c, r) }
    suspend fun parameterDefaultNull(c: Context? = null) { manager.getCredential(c!!, r) }
    suspend fun wrongInitializer() { val c: Context = "x"; manager.getCredential(c, r) }
    suspend fun unresolvedInitializer() { val c: Context = nowhere(); manager.getCredential(c, r) }
    suspend fun annotated(a: Activity) { @Suppress("x") val c: Context = MutableContextWrapper(a); manager.getCredential(c, r) }
    suspend fun annotatedUse(a: Activity) { val c: Context = MutableContextWrapper(a); manager.getCredential(@Suppress("x") c, r) }
    suspend fun returned(a: Activity) { val c: Context = run { wrapped(a) }; manager.getCredential(c, r) }
    suspend fun triedInitializer(a: Activity) { val c: Context = try { wrapped(a) } catch (e: Exception) { a }; manager.getCredential(c, r) }
    suspend fun captured(a: Activity) { val c: Context = MutableContextWrapper(a); listOf(1).forEach { manager.getCredential(c, r) } }
    suspend fun assigned(a: Activity) { var d: Context? = null; val c: Context = MutableContextWrapper(a).also { d = it }; manager.getCredential(c, r) }
    suspend fun whenSubject(a: Activity) { when (val c: Context = MutableContextWrapper(a)) { else -> manager.getCredential(c, r) } }

    suspend fun topLevel() { manager.getCredential(top, r) }
    suspend fun topLevelPrivate() { manager.getCredential(topPrivate, r) }
    suspend fun topLevelRaw() { manager.getCredential(topRaw, r) }
    suspend fun topLevelQualified() { manager.getCredential(com.example.topPrivate, r) }
    suspend fun objectField() { manager.getCredential(App.field, r) }
    suspend fun objectProperty() { manager.getCredential(App.property, r) }
    suspend fun objectRaw() { manager.getCredential(App.raw, r) }
    suspend fun objectNone() { manager.getCredential(App.none!!, r) }
}

class Properties(private val ctor: Context, val ctorPublic: Context, private val manager: CredentialManager, private val r: GetCredentialRequest, private val ctorDefault: Context = MutableContextWrapper(App)) {
    private val field: Context = MutableContextWrapper(App)
    val property: Context = MutableContextWrapper(App)
    val propertyRaw: Context = App
    private val fieldRaw: Context = Activity()
    private lateinit var late: Context
    private var none: Context? = null
    private val lazily: Context by lazy { MutableContextWrapper(App) }
    val lazilyPublic: Context by lazy { MutableContextWrapper(App) }
    private val lazilyRaw by lazy { Activity() }
    private val computed: Context get() = MutableContextWrapper(App)
    private var setter: Context = MutableContextWrapper(App)
        set(value) { field = value }
    private var getter: Context = MutableContextWrapper(App)
        get() = field
    @JvmField val exposed: Context = MutableContextWrapper(App)
    private val typedWrapper: MutableContextWrapper = MutableContextWrapper(App)
    private val initialized: Context
    init { initialized = MutableContextWrapper(App) }

    suspend fun ctor() { manager.getCredential(ctor, r) }
    suspend fun ctorPublic() { manager.getCredential(ctorPublic, r) }
    suspend fun ctorDefault() { manager.getCredential(ctorDefault, r) }
    suspend fun field() { manager.getCredential(field, r) }
    suspend fun fieldThis() { manager.getCredential(this.field, r) }
    suspend fun property() { manager.getCredential(property, r) }
    suspend fun propertyThis() { manager.getCredential(this.property, r) }
    suspend fun propertyRaw() { manager.getCredential(propertyRaw, r) }
    suspend fun fieldRaw() { manager.getCredential(fieldRaw, r) }
    suspend fun late() { manager.getCredential(late, r) }
    suspend fun none() { manager.getCredential(none!!, r) }
    suspend fun noneSmart() { if (none != null) manager.getCredential(none, r) }
    suspend fun lazily() { manager.getCredential(lazily, r) }
    suspend fun lazilyPublic() { manager.getCredential(lazilyPublic, r) }
    suspend fun lazilyRaw() { manager.getCredential(lazilyRaw, r) }
    suspend fun computed() { manager.getCredential(computed, r) }
    suspend fun setter() { manager.getCredential(setter, r) }
    suspend fun getter() { manager.getCredential(getter, r) }
    suspend fun exposed() { manager.getCredential(exposed, r) }
    suspend fun typedWrapper() { manager.getCredential(typedWrapper, r) }
    suspend fun initialized() { manager.getCredential(initialized, r) }
    suspend fun other(o: Properties) { manager.getCredential(o.exposed, r); manager.getCredential(o.field, r); manager.getCredential(o.property, r) }
    suspend fun safe(o: Properties?) { manager.getCredential(o?.exposed!!, r) }

    companion object {
        private val shared: Context = MutableContextWrapper(App)
        lateinit var instance: Context
        suspend fun shared(manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(shared, r) }
        suspend fun instance(manager: CredentialManager, r: GetCredentialRequest) { manager.getCredential(instance, r) }
    }
    suspend fun companionField() { manager.getCredential(shared, r) }
}

fun <T> same(t: T): T = t

class Inference(private val manager: CredentialManager, private val r: GetCredentialRequest) {
    suspend fun generic(a: Activity) { val c: Context = same(a); manager.getCredential(c, r) }
    suspend fun genericWrapper(a: Activity) { val c: Context = same(wrapped(a)); manager.getCredential(c, r) }
    suspend fun genericUp(a: Activity) { val c: Context = same<Context>(a); manager.getCredential(c, r) }
    suspend fun let(a: Activity) { val c: Context = a.let { it }; manager.getCredential(c, r) }
    suspend fun letConditional(a: Activity, b: Boolean) { val c: Context = a.let { if (b) it else wrapped(it) }; manager.getCredential(c, r) }
    suspend fun also(a: Activity) { val c: Context = a.also { println() }; manager.getCredential(c, r) }
    suspend fun with(a: Activity) { val c: Context = with(a) { this }; manager.getCredential(c, r) }
    suspend fun element(l: List<Activity>) { val c: Context = l.first(); manager.getCredential(c, r) }
    suspend fun elementOr(l: List<Activity>) { val c: Context = l.firstOrNull() ?: return; manager.getCredential(c, r) }
    suspend fun createdList(a: Activity) { val c: Context = listOf(a).first(); manager.getCredential(c, r) }
    suspend fun createdListWrapper(a: Activity) { val c: Context = listOf(wrapped(a), wrapped(a)).first(); manager.getCredential(c, r) }
    suspend fun argument(a: Activity) { manager.getCredential(same(a), r); manager.getCredential(same<Context>(a), r) }
    suspend fun asserted(a: Activity?) { val c: Context = a!!; manager.getCredential(c, r) }
    suspend fun castElvis(a: Context) { val c: Context = (a as? Activity) ?: throw Exception(); manager.getCredential(c, r) }
    suspend fun getters(a: Activity) { val c = a.applicationContext; manager.getCredential(c, r) }
    suspend fun gettersApply(a: Activity) { a.apply { val c = applicationContext; manager.getCredential(c, r) } }
    suspend fun smartGetter(a: Activity) { a.apply { if (applicationContext is MutableContextWrapper) manager.getCredential(applicationContext, r) } }
}
