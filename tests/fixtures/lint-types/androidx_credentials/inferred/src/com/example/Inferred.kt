package com.example

import android.app.Activity
import android.app.Application
import android.content.Context
import android.content.ContextWrapper
import android.content.MutableContextWrapper
import android.os.Parcelable
import android.view.View
import android.widget.TextView
import androidx.credentials.*
import androidx.lifecycle.*

fun <T : Activity> act(): T = TODO()
fun <T : Activity> actN(): T? = TODO()
fun <T : Runnable> run1(): T = TODO()
fun <T> bothB(): T where T : Activity, T : Runnable = TODO()
fun <T> bothA(): T where T : Runnable, T : Activity = TODO()
fun <T : MutableContextWrapper> mut(): T = TODO()
fun <T : S, S : Activity> link(): T = TODO()
fun <T : Comparable<T>> cmp(): T = TODO()
fun <T : Context> ctxT(): T = TODO()
fun <T> any(): T = TODO()
fun <T : Any> anyN(): T = TODO()
fun <T : Any> anyQ(): T? = TODO()
fun <T : Activity> viaArg(c: (T) -> Unit): T = TODO()
fun <T : Activity> viaCls(c: Class<T>): T = TODO()
fun <T : Activity> Class<T>.ext(): T = TODO()
fun <T : Activity> listT(): List<T> = TODO()
fun <T : Activity> boxT(): Box<T> = TODO()
class Box<T>(val v: T)
class BoxA<T : Activity> { val v: T get() = TODO(); fun g(): T = TODO(); fun <R : T> h(): R = TODO() }
fun <T : MutableContextWrapper> consume(c: T) {}

class Inf(private val m: CredentialManager, private val r: GetCredentialRequest, private val vm: AndroidViewModel) {
    suspend fun a1() { m.getCredential(act(), r) }
    suspend fun a2() { m.getCredential(actN()!!, r) }
    suspend fun a3() { m.getCredential(run1(), r) }
    suspend fun a4() { m.getCredential(bothB(), r) }
    suspend fun a5() { m.getCredential(bothA(), r) }
    suspend fun a6() { m.getCredential(mut(), r) }
    suspend fun a7() { m.getCredential(link(), r) }
    suspend fun a8() { m.getCredential(ctxT(), r) }
    suspend fun a9() { m.getCredential(any(), r) }
    suspend fun a10() { m.getCredential(anyN(), r) }
    suspend fun a11() { m.getCredential(anyQ()!!, r) }
    suspend fun a12() { m.getCredential(viaArg { }, r) }
    suspend fun a13() { m.getCredential(viaCls(Activity::class.java), r) }
    suspend fun a14() { m.getCredential(Activity::class.java.ext(), r) }
    suspend fun a15() { m.getCredential(listT().first(), r) }
    suspend fun a16() { m.getCredential(vm.getApplication(), r) }
    suspend fun a17() { m.getCredential(context = vm.getApplication(), request = r) }
    suspend fun a18() { m.getCredential((vm.getApplication()), r) }
    suspend fun a19() { m.getCredential(vm.getApplication() as Context, r) }
    suspend fun b1() { val c: Context = act(); m.getCredential(c, r) }
    suspend fun b2() { val c: Context? = actN(); m.getCredential(c!!, r) }
    suspend fun b3() { val c: Context = run1(); m.getCredential(c, r) }
    suspend fun b4() { val c: Context = bothB(); m.getCredential(c, r) }
    suspend fun b5() { val c: Context = bothA(); m.getCredential(c, r) }
    suspend fun b6() { val c: Context = mut(); m.getCredential(c, r) }
    suspend fun b7() { val c: Context = link(); m.getCredential(c, r) }
    suspend fun b8() { val c: Context = ctxT(); m.getCredential(c, r) }
    suspend fun b9() { val c: Context = any(); m.getCredential(c, r) }
    suspend fun b10() { val c: Context = anyN(); m.getCredential(c, r) }
    suspend fun b11() { val c: Context = anyQ() ?: return; m.getCredential(c, r) }
    suspend fun b12() { val c: Context = viaArg { }; m.getCredential(c, r) }
    suspend fun b13() { val c: ContextWrapper = act(); m.getCredential(c, r) }
    suspend fun b14() { val c: MutableContextWrapper = ctxT(); m.getCredential(c, r) }
    suspend fun b15() { val c: Activity = ctxT(); m.getCredential(c, r) }
    suspend fun b16() { val c: Any = act(); m.getCredential(c as Context, r) }
    suspend fun b17() { val c: List<Context> = listT(); m.getCredential(c[0], r) }
    suspend fun b18() { val c: List<Context> = listT(); c.forEach { m.getCredential(it, r) } }
    suspend fun b19() { val c: Context = vm.getApplication(); m.getCredential(c, r) }
    suspend fun b20() { val c = vm.getApplication<Application>(); m.getCredential(c, r) }
    suspend fun b21() { val c: Context = BoxA<Activity>().h(); m.getCredential(c, r) }
    suspend fun b22() { m.getCredential(BoxA<Activity>().h(), r) }
    suspend fun b23() { m.getCredential(BoxA<Activity>().v, r) }
    suspend fun b24(b: BoxA<*>) { m.getCredential(b.v, r) }
    suspend fun b25(b: BoxA<*>) { m.getCredential(b.g(), r) }
    suspend fun b26(b: BoxA<*>) { m.getCredential(b.h(), r) }
    suspend fun b27(v: View) { val t: TextView = v.findViewById(1); m.getCredential(t.context, r) }
    suspend fun b28(v: View) { val t = v.findViewById<TextView>(1); m.getCredential(t.context, r) }
    suspend fun b29(l: List<Activity>) { val c: Context = l.maxByOrNull { it.taskId }!!; m.getCredential(c, r) }
    suspend fun b30(l: List<Activity>) { val c: Context = l.reduce { a, b -> a }; m.getCredential(c, r) }
    suspend fun b31(l: List<Activity>) { val c: Context = l.fold(l[0]) { a, b -> a }; m.getCredential(c, r) }
    suspend fun b32(l: List<Activity>) { val c = l.fold<Activity, Context>(l[0]) { a, b -> MutableContextWrapper(a) }; m.getCredential(c, r) }
    suspend fun b33(l: List<Activity>) { val c: Context = l.fold(MutableContextWrapper(null)) { a, b -> a }; m.getCredential(c, r) }
    suspend fun b34(l: List<Activity>, w: Context) { val c = l.fold(w) { a, b -> MutableContextWrapper(a) }; m.getCredential(c, r) }
    suspend fun b35(a: Activity) { val c: Context = with(MutableContextWrapper(a)) { this }; m.getCredential(c, r) }
    suspend fun b36(a: Activity) { val c: Context = Box(a).v; m.getCredential(c, r) }
    suspend fun b37(a: MutableContextWrapper) { val c: Context = Box(a).v; m.getCredential(c, r) }
    suspend fun b38(a: MutableContextWrapper) { val c: Box<Context> = Box(a); m.getCredential(c.v, r) }
    suspend fun b39(a: MutableContextWrapper) { val b: Context = a; val c = Box(b); m.getCredential(c.v, r) }
    suspend fun b40(a: Activity) { val c: Context = a; m.getCredential(any<Activity>(), r); listOf(c).forEach { m.getCredential(it, r) } }
    suspend fun b41(a: Activity) { m.getCredential(boxT<Activity>().v, r) }
    suspend fun b42(a: Activity) { val b: Box<Activity> = boxT(); m.getCredential(b.v, r) }
    suspend fun b43(a: Activity?, b: Activity) { val c: Context = listOf(a, b).filterNotNull().first(); m.getCredential(c, r) }
    suspend fun b44(a: Activity?) { val c: Context = listOfNotNull(a).single(); m.getCredential(c, r) }
    suspend fun b45(a: Activity) { fun ret(): Context = return a; m.getCredential(ret(), r) }
    suspend fun b46(a: Activity) { val c: Context by lazy(LazyThreadSafetyMode.NONE) { act() }; m.getCredential(c, r) }
    fun ret(): Context = act()
    fun ret2() = act<Activity>()
    suspend fun b47() { m.getCredential(ret(), r); }
    suspend fun b48() { m.getCredential(ret2(), r); }
    private val pr: Context = act()
    private val pr2: Context = any()
    private val pr3: Context = vm.getApplication()
    private val pr4 = vm.getApplication<Application>().baseContext
    suspend fun b49() { m.getCredential(pr, r); }
    suspend fun b50() { m.getCredential(pr2, r); }
    suspend fun b51() { m.getCredential(pr3, r); }
    suspend fun b52() { m.getCredential(pr4, r); }
}
class Vm2(app: Application, val m: CredentialManager, val r: GetCredentialRequest) : AndroidViewModel(app) {
    private val c: Context = getApplication()
    private val d = getApplication<Application>()
    suspend fun a() { m.getCredential(c, r) }
    suspend fun b() { m.getCredential(d, r) }
    suspend fun c() { with(getApplication<Application>()) { m.getCredential(this, r) } }
    suspend fun d() { m.getCredential(getApplication<Application>().applicationContext, r) }
    suspend fun e() { m.getCredential(this.getApplication(), r) }
}
