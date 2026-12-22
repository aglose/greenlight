package test.pkg

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

lateinit var rc: Context
class Id
private fun b(c: Context) = NotificationCompat.Builder(c, "ch")
fun gb() = PendingIntent.getActivity(rc, 0, Intent("x"), 0)

class R1(val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0), val id: Id) { fun f() { b(rc).setContentIntent(pi) } }
class R2(@get:JvmSynthetic val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)) { fun f() { b(rc).setContentIntent(pi) } }
class R3(@get:JvmName("x") val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)) { fun f() { b(rc).setContentIntent(pi) } }
class R4(@Deprecated("x", level = DeprecationLevel.HIDDEN) val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)) { fun f() { b(rc).setContentIntent(pi) } }
class R5 @Deprecated("x", level = DeprecationLevel.HIDDEN) constructor(val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)) { fun f() { b(rc).setContentIntent(pi) } }
class R6 @JvmSynthetic constructor(val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)) { fun f() { b(rc).setContentIntent(pi) } }
class R7(@JvmField val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0), id: Id) { fun f() { b(rc).setContentIntent(pi) } }
class R8(@JvmSynthetic @JvmField val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)) { fun f() { b(rc).setContentIntent(pi) } }
class R9(internal val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)) { fun f() { b(rc).setContentIntent(pi) } }
class R10(private val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0), private val id: Id) { fun f() { b(rc).setContentIntent(pi) } }
class R11 private constructor(private val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0), private val id: Id) { fun f() { b(rc).setContentIntent(pi) } }
class R12 { constructor(pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0), id: Id) { b(rc).setContentIntent(pi) } }
class R13 { @Deprecated("x", level = DeprecationLevel.HIDDEN) constructor(pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)) { b(rc).setContentIntent(pi) } }
class R14 { @JvmSynthetic constructor(pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)) { b(rc).setContentIntent(pi) } }
class R15(pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0), id: Id) { init { b(rc).setContentIntent(pi) } }
class R16(var pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)) {
    fun f() { val o = this; o.pi = gb(); b(rc).setContentIntent(o.pi) }
    inner class In { init { pi = gb(); b(rc).setContentIntent(pi) } }
    init { object : Runnable { override fun run() { b(rc).setContentIntent(pi) } } }
    companion object { fun f(r: R16) = b(rc).setContentIntent(r.pi) }
}
data class R17(val pi: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0), var pj: PendingIntent = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0))
fun use(r: R17, n: R17?) {
    b(rc).setContentIntent(r.pi)
    r.pj = gb()
    b(rc).setContentIntent(r.pj)
    r.apply { b(rc).setContentIntent(pi) }
    r.let { b(rc).setContentIntent(it.pi) }
    n?.let { b(rc).setContentIntent(it.pi) }
    n?.run { b(rc).setContentIntent(pi) }
    b(rc).setContentIntent(n?.pi)
    b(rc).setContentIntent(n!!.pi)
    with(r) { b(rc).setContentIntent(this.pi) }
    listOf(r).forEach { b(rc).setContentIntent(it.pi) }
    listOf(r).forEach { (p) -> b(rc).setContentIntent(p) }
    val (a, _) = r
    b(rc).setContentIntent(a)
    b(rc).setContentIntent(r.copy().pi)
    b(rc).setContentIntent(R17().pi)
    (r as Any as? R17)?.let { b(rc).setContentIntent(it.pi) }
    val pi = gb()
    r.apply { b(rc).setContentIntent(pi) }
    r.apply { b(rc).setContentIntent(this.pi) }
}
fun assigns(flag: Boolean) {
    var p = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    p = p
    b(rc).setContentIntent(p)
    var q: PendingIntent? = null
    run { q = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0) }
    b(rc).setContentIntent(q)
    val r: PendingIntent = if (flag) { val s = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0); s } else gb()
    b(rc).setContentIntent(r)
    var t = gb()
    for (i in 0..1) { b(rc).setContentIntent(t); t = PendingIntent.getBroadcast(rc, i, Intent("x"), 0) }
    b(rc).setContentIntent(t)
    var u = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    try { u = gb() } catch (e: Exception) { u = PendingIntent.getBroadcast(rc, 1, Intent("x"), 0) } finally { b(rc).setContentIntent(u) }
    var v = gb()
    when { flag -> v = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0); else -> v = gb() }
    b(rc).setContentIntent(v)
    var w = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    b(rc).also { w = gb() }.setContentIntent(w)
    b(rc).setContentIntent(w.also { w = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0) })
    val x = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0); fun g(x: PendingIntent) { b(rc).setContentIntent(x) }; g(x)
    var y = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    fun h() { b(rc).setContentIntent(y) }
    y = gb(); h()
    val z by lazy { b(rc).setContentIntent(y) }
    println(z)
    lateinit var aa: PendingIntent
    aa = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    b(rc).setContentIntent(aa)
    @Suppress("x") var bb = gb()
    @Suppress("x") bb = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    b(rc).setContentIntent(bb)
    l@ bb = gb()
    b(rc).setContentIntent(bb)
    if (flag) return else bb = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    b(rc).setContentIntent(bb)
    while (run { bb = gb(); flag }) { b(rc).setContentIntent(bb); bb = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0) }
    b(rc).setContentIntent(bb)
}
