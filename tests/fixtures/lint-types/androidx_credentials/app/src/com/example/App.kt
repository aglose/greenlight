package com.example

import android.app.Activity
import android.app.Application
import android.app.Dialog
import android.content.*
import android.view.*
import androidx.activity.ComponentActivity
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.credentials.*
import androidx.fragment.app.*
import androidx.lifecycle.*
import com.example.lib.*
import com.example.lib.getCredential as gc
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

typealias M = CredentialManager
typealias R = GetCredentialRequest
typealias W = MutableContextWrapper
@Composable fun C1(m: M, r: R) { val context = LocalContext.current; val s = rememberCoroutineScope(); s.launch { m.getCredential(context, r) } }
@Composable fun C2(m: M, r: R) { val s = rememberCoroutineScope(); val v = LocalView.current; s.launch { m.getCredential(v.context, r) } }
@Composable fun C3(m: M, r: R) { val c = LocalContext.current; val w = remember(c) { W(c) }; LaunchedEffect(Unit) { m.getCredential(w, r); m.getCredential(c, r) } }
@Composable fun C4(m: M, r: R) { val c by rememberUpdatedState(LocalContext.current); LaunchedEffect(Unit) { m.getCredential(c, r) } }
@Composable fun C5(m: M, r: R) { val c = rememberUpdatedState(W(LocalContext.current)); LaunchedEffect(Unit) { m.getCredential(c.value, r) } }
@Composable fun C6(m: M, r: R, c: Context = LocalContext.current) { LaunchedEffect(Unit) { m.getCredential(c, r) } }
@Composable fun C7(m: M, r: R) { val c = LocalContext.current as Activity; LaunchedEffect(Unit) { m.getCredential(c, r) } }
@Composable fun C8(m: M, r: R) { CompositionLocalProvider(LocalContext provides W(LocalContext.current)) { val c = LocalContext.current; LaunchedEffect(Unit) { m.getCredential(c, r) } } }
@Composable fun C9(m: M, r: R) { val c = LocalContext.current; val x = remember { mutableStateOf<Context>(c) }; LaunchedEffect(Unit) { m.getCredential(x.value, r) } }
class Fr(val m: M, val r: R) : Fragment() {
    fun d1() { lifecycleScope.launch { m.getCredential(requireContext(), r) } }
    fun d2() { lifecycleScope.launch { m.getCredential(requireActivity(), r) } }
    fun d3() { lifecycleScope.launch { m.getCredential(context ?: return@launch, r) } }
    fun d4() { lifecycleScope.launch { m.getCredential(activity!!, r) } }
    fun d5() { lifecycleScope.launch { m.getCredential(context!!, r) } }
    fun d6() { val a = activity ?: return; lifecycleScope.launch { m.getCredential(a, r) } }
    fun d7() { activity?.let { lifecycleScope.launch { m.getCredential(it, r) } } }
    fun d8() { activity?.run { lifecycleScope.launch { m.getCredential(this@run, r) } } }
    fun d9() { val c = context; if (c != null) lifecycleScope.launch { m.getCredential(c, r) } }
    fun d10(v: View) { v.setOnClickListener { lifecycleScope.launch { m.getCredential(it.context, r) } } }
    fun d11(v: View) { v.setOnClickListener { b -> lifecycleScope.launch { m.getCredential(context = b.context, request = r) } } }
    fun d12() { viewLifecycleOwner.lifecycleScope.launch(Dispatchers.IO) { runCatching { m.getCredential(requireContext(), r) }.onFailure { m.getCredential(requireActivity(), r) } } }
    fun d13() { activity?.also { a -> lifecycleScope.launch { m.getCredential(a, r) } } }
    fun d14() { (activity as? ComponentActivity)?.let { a -> lifecycleScope.launch { m.getCredential(a, r) } } }
}
class Vm(app: Application, val m: M, val r: R) : AndroidViewModel(app) {
    fun e1() { viewModelScope.launch { m.getCredential(getApplication(), r) } }
    fun e2() { viewModelScope.launch { m.getCredential(getApplication<Application>(), r) } }
    fun e3() { val app: Application = getApplication(); viewModelScope.launch { m.getCredential(app, r) } }
    fun e4() { val app: Context = getApplication(); viewModelScope.launch { m.getCredential(app, r) } }
    fun e5(f: Flow<Activity>) { viewModelScope.launch { f.collect { m.getCredential(it, r) } } }
    fun e6(f: Flow<Context>) { f.onEach { m.getCredential(it, r) }.launchIn(viewModelScope) }
    fun e7(f: Flow<Context>) { f.map { W(it) }.onEach { m.getCredential(it, r) }.launchIn(viewModelScope) }
    fun e8(f: StateFlow<Context?>) { viewModelScope.launch { m.getCredential(f.value!!, r) } }
    fun e9(f: StateFlow<Context?>) { viewModelScope.launch { m.getCredential(f.filterNotNull().first(), r) } }
    fun e10(f: StateFlow<W?>) { viewModelScope.launch { m.getCredential(f.filterNotNull().first(), r) } }
    fun e11(f: java.lang.ref.WeakReference<Activity>) { viewModelScope.launch { m.getCredential(f.get()!!, r) } }
    fun e12(f: java.lang.ref.WeakReference<Activity>) { viewModelScope.launch { val a = f.get() ?: return@launch; m.getCredential(a, r) } }
}
class S1(val s: Session<Activity>, val w: Session<W>, val st: Session<*>, val ms: MSession, val t: Two<Activity, W>) : Base() {
    override val ctx: MutableContextWrapper get() = TODO()
    override fun mk(): MutableContextWrapper = TODO()
    suspend fun g1(m: M, r: R) = m.getCredential(s.c, r)
    suspend fun g2(m: M, r: R) = m.getCredential(w.c, r)
    suspend fun g3(m: M, r: R) = m.getCredential(st.c, r)
    suspend fun g4(m: M, r: R) = m.getCredential(ms.c, r)
    suspend fun g5(m: M, r: R) { val (x, y) = t; m.getCredential(x, r); m.getCredential(y, r) }
    suspend fun g6(m: M, r: R) = m.getCredential(ctx, r)
    suspend fun g7(m: M, r: R) = m.getCredential(mk(), r)
    suspend fun g8(m: M, r: R) = m.getCredential(super.ctx, r)
    suspend fun g9(m: M, r: R) = m.getCredential(super.mk(), r)
    suspend fun g10(m: M, r: R) = m.getCredential((this as Base).mk(), r)
    suspend fun g11(m: M, r: R) = m.getCredential(late, r)
    suspend fun g12(m: M, r: R) = m.getCredential("".asCtx, r)
    suspend fun g13(m: M, r: R) = m.getCredential(a, r)
    suspend fun g14(m: M, r: R, p: Provider) = m.getCredential(p.context, r)
    suspend fun g15(m: M, r: R, p: PImpl) = m.getCredential(p.context, r)
    suspend fun g16(m: M, r: R, p: Provider) { if (p is PImpl) m.getCredential(p.context, r) }
    suspend fun g17(m: M, r: R, p: Provider) { (p as? PImpl)?.run { m.getCredential(context, r) } }
    suspend fun g18(m: M, r: R) = m.gc(a, r)
    suspend fun g19(m: M, r: R) = m.gc(a, r, true)
    suspend fun g20(m: M, r: R) { val b: Base = this; m.getCredential(b.mk(), r) }
    suspend fun g21(m: M, r: R) { val (x) = listOf(a); m.getCredential(x, r); for (q in listOf(a)) m.getCredential(q, r); listOf<Context>(a).forEach { m.getCredential(it, r) } }
    suspend fun g22(m: M, r: R) { for ((i, q) in listOf(a).withIndex()) m.getCredential(q, r); mapOf(1 to a).forEach { (k, v) -> m.getCredential(v, r) } }
    suspend fun g23(m: M, r: R) { val f: suspend (Context) -> Unit = { m.getCredential(it, r) }; val g: suspend Context.() -> Unit = { m.getCredential(this, r) }; val h = suspend { m.getCredential(context = a, request = r) } }
    suspend fun g24(m: M, r: R) { val f = fun(c: Context) = runBlocking { m.getCredential(c, r) }; val g = fun Activity.() = runBlocking { m.getCredential(this@g24, r) } }
}
suspend fun S1.x() {}
context(c: Context) suspend fun k1(m: M, r: R) { m.getCredential(c, r) }
context(c: Activity, m: M) suspend fun k2(r: R) { m.getCredential(c, r) }
suspend fun k3(m: M?, r: R, c: Context) { m?.getCredential(c, r); m!!.getCredential(c, r); (m as M).getCredential(c, r); m.`getCredential`(c, r) }
suspend fun k4(m: M, r: R, c: Context) { m
    // why
    .getCredential( /* a */
        // b
        c, // é
        r
    ); "é${m.getCredential(c, r)}"; """
   ééé ${m.getCredential(
      context = c, request = r)}""" }
suspend fun k5(r: R, c: Context) { CredentialManager.create(c).getCredential(c, r); CredentialManager.create(c).createCredential(c, TODO() as CreateCredentialRequest); CredentialManager.create(c).prepareGetCredential(r) }
suspend fun k6(r: R, c: Context, p: PrepareGetCredentialResponse) { CredentialManager.create(c).getCredential(c, p.pendingGetCredentialHandle!!) }
suspend fun k7(m: M, r: R) { m.getCredential(context = object : ContextWrapper(null) {}, r) }
suspend fun k8(m: M, r: R, c: Context) { m.getCredential(c.createConfigurationContext(null), r); m.getCredential(c.applicationContext as Application, r); m.getCredential(Dialog(c).context, r); m.getCredential(ContextThemeWrapper(c, 1), r) }
