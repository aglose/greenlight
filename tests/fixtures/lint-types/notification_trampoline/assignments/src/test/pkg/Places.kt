package test.pkg

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import androidx.core.app.PendingIntentCompat

lateinit var pc: Context
private fun b(c: Context) = NotificationCompat.Builder(c, "ch")
private fun br() = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)

fun compat() {
    val i = Intent(pc, JavaX::class.java)
    val a = PendingIntentCompat.getBroadcast(pc, 0, i, 0, false)
    b(pc).setContentIntent(a)
    val c = PendingIntentCompat.getService(pc, 0, i, 0, false)
    b(pc).setContentIntent(c)
    val d = PendingIntentCompat.getBroadcast(pc, 0, Intent(pc, JavaX::class.java), 0, false)
    b(pc).setContentIntent(d)
}

val topObject = object : Runnable {
    private val own = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)
    init { b(pc).setContentIntent(own) }
    override fun run() { b(pc).setContentIntent(own) }
}
private val privateTopObject = object : Runnable {
    private val own = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)
    override fun run() { b(pc).setContentIntent(own) }
}
val lazyObject by lazy { object : Runnable {
    private val own = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)
    override fun run() { b(pc).setContentIntent(own); val p = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0); b(pc).setContentIntent(p) }
} }

open class Takes(val r: Any)
class Places(val o: Runnable = object : Runnable {
    private val own = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)
    override fun run() { b(pc).setContentIntent(own) }
}, val n: Int) : Takes(object : Runnable {
    private val own = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)
    override fun run() { b(pc).setContentIntent(own); val p = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0); b(pc).setContentIntent(p) }
}) {
    val field = object : Runnable {
        private val own = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)
        override fun run() { b(pc).setContentIntent(own) }
    }
    val getter get() = object : Runnable {
        private val own = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)
        override fun run() { b(pc).setContentIntent(own) }
    }
    init {
        object : Runnable {
            private val own = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)
            override fun run() { b(pc).setContentIntent(own) }
        }
        class InInit(val p: PendingIntent = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0), var q: PendingIntent = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0), val n: Int) {
            private val own = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)
            fun f() { b(pc).setContentIntent(own); b(pc).setContentIntent(p); b(pc).setContentIntent(q) }
            init { q = PendingIntent.getActivity(pc, 0, Intent("x"), 0); b(pc).setContentIntent(q) }
        }
    }
    constructor(c: Context) : this(n = run { val pi = PendingIntent.getBroadcast(c, 0, Intent("x"), 0); b(c).setContentIntent(pi); 1 }) {
        val pi = PendingIntent.getBroadcast(c, 0, Intent("x"), 0); b(c).setContentIntent(pi)
    }
    val fn = fun(c: Context) { val pi = PendingIntent.getBroadcast(c, 0, Intent("x"), 0); b(c).setContentIntent(pi) }
    val la: (Context) -> Unit = { c -> val pi = PendingIntent.getBroadcast(c, 0, Intent("x"), 0); b(c).setContentIntent(pi) }
    fun default(x: Any = run { val pi = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0); b(pc).setContentIntent(pi) }) = x
    fun ext(pi: PendingIntent) {
        fun Context.inner() { b(this).setContentIntent(pi) }
        val pi = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)
        fun Context.inner2() { b(this).setContentIntent(pi) }
        pc.inner(); pc.inner2()
    }
}

enum class Ent { A { override fun f() { object : Runnable { private val own = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0); override fun run() { b(pc).setContentIntent(own) } } } }; abstract fun f() }

class Labels {
    private var pi: PendingIntent? = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0)
    inner class In { private val pi: PendingIntent? = null; fun f() { b(pc).setContentIntent(pi); b(pc).setContentIntent(this@Labels.pi); b(pc).setContentIntent(this.pi) } }
    fun f(o: Labels?) {
        pi?.let { b(pc).setContentIntent(it) }
        pi?.let { pi -> b(pc).setContentIntent(pi) }
        if (o != null) b(pc).setContentIntent(o.pi)
        b(pc).setContentIntent(if (o == null) pi else null)
        val pi = pi
        b(pc).setContentIntent(pi)
        val copy = this.pi ?: return
        b(pc).setContentIntent(copy)
    }
    fun g(pi: PendingIntent?) { b(pc).setContentIntent(pi); b(pc).setContentIntent(this.pi) }
}

class Shadowed(private val pi: PendingIntent = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0), n: Int) {
    fun f() { val pi = PendingIntent.getActivity(pc, 0, Intent("x"), 0); b(pc).setContentIntent(pi) }
    fun g() = listOf(PendingIntent.getActivity(pc, 0, Intent("x"), 0)).map { pi -> b(pc).setContentIntent(pi) }
    fun h() { for (pi in listOf<PendingIntent>()) b(pc).setContentIntent(pi); b(pc).setContentIntent(pi) }
    fun i() { try { println() } catch (pi: Exception) { println(pi) }; b(pc).setContentIntent(pi) }
    fun j(n: Any) { if (n is Shadowed) b(pc).setContentIntent(n.pi); (n as? Shadowed)?.run { b(pc).setContentIntent(pi) } }
}
sealed interface Si { class C(val pi: PendingIntent = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0), n: Int) : Si { fun f() = b(pc).setContentIntent(pi) } }
class Gx<T>(val pi: PendingIntent = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0), val t: T) { fun f(g: Gx<String>) { b(pc).setContentIntent(pi); b(pc).setContentIntent(g.pi) } }
class Rcv(private val pi: PendingIntent = PendingIntent.getBroadcast(pc, 0, Intent("x"), 0), val n: Int) : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { b(c).setContentIntent(pi).setFullScreenIntent(pi, n == 0) } }
class Vararg(vararg val pis: PendingIntent = arrayOf(PendingIntent.getBroadcast(pc, 0, Intent("x"), 0))) { fun f() { b(pc).setContentIntent(pis[0]) } }
