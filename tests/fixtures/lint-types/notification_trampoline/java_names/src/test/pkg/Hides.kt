package test.pkg

import android.app.PendingIntent
import android.app.PendingIntent.getBroadcast
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import test.pkg.JavaHost.INTENT
import test.pkg.JavaHost.PI
import third.pkg.*

lateinit var hc: Context
private fun b(c: Context) = NotificationCompat.Builder(c, "ch")
private val other = Intent("x")
private val mine = Intent("x")

fun starAliases() {
    val a = Intent(hc, Al::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, a, 0))
    val n = Intent(hc, NotHidden::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, n, 0))
    val e = Intent(hc, Exception::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, e, 0))
    val i = IntentAlias(hc, JavaX::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, i, 0))
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, INTENT, 0))
    b(hc).setContentIntent(PI)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, third.pkg.Holder.shared, 0))
}

class Sub2 : JavaHost() {
    fun f() {
        b(hc).setContentIntent(getBroadcast(hc, 0, Intent("x"), 0))
        b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, mine, 0))
        b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, other, 0))
        b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, this.mine, 0))
        val v = getBroadcast(hc, 0, mine, 0)
        b(hc).setContentIntent(v)
    }
}

fun JavaHost.f() {
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, other, 0))
    with(this) { b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, other, 0)) }
}

fun literals() {
    val bound = Intent(hc, JavaX()::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, bound, 0))
    val prim = Intent(hc, JavaX::class.javaPrimitiveType)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, prim, 0))
    val obj = Intent(hc, JavaX::class.javaObjectType)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, obj, 0))
    val ann = Intent(hc, @Suppress("x") JavaX::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, ann, 0))
    val par = Intent(hc, (JavaX::class.java))
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, par, 0))
    val cond = Intent(hc, if (hc == null) JavaX::class.java else Kt::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, cond, 0))
    val cast = Intent(hc, JavaX::class.java as Class<*>)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, cast, 0))
    val bang = Intent(hc, JavaX::class.java!!)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, bang, 0))
    val copy = Intent(Intent(hc, JavaX::class.java))
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, copy, 0))
    val applied = Intent(hc, JavaX::class.java).also { it.action = "x" }
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, applied, 0))
    val chooser = Intent.createChooser(Intent(hc, JavaX::class.java), "x")
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, chooser, 0))
    val four = Intent("a", null, hc, JavaX::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, four, 0))
    val setClass = Intent().setClass(hc, JavaX::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, setClass, 0))
    val fq = android.content.Intent(hc, test.pkg.JavaX::class.java)
    b(hc).setContentIntent(android.app.PendingIntent.getBroadcast(hc, 0, fq, 0))
    val arr = Intent(hc, Array<JavaX>::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, arr, 0))
    val int = Intent(hc, Int::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, int, 0))
    val str = Intent(hc, String::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, str, 0))
}

open class KtIntent(c: Context, k: Class<*>) : Intent(c, k)
class KtIntent2 : Intent(hc, JavaX::class.java)
class KtIntent3(c: Context, k: Class<out Any>, n: Int = 0) : Intent(c, k)
fun make(c: Context, k: Class<*>): Intent = Intent(c, k)
infix fun Context.to2(k: Class<*>): Intent = Intent(this, k)
operator fun Context.invoke(k: Class<*>): Intent = Intent(this, k)
operator fun Context.get(k: Class<*>): Intent = Intent(this, k)

fun makers() {
    val a = KtIntent(hc, JavaX::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, a, 0))
    val c = KtIntent2()
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, c, 0))
    val d = KtIntent3(hc, JavaX::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, d, 0))
    val e = make(hc, JavaX::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, e, 0))
    val f = hc to2 JavaX::class.java
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, f, 0))
    val g = hc(JavaX::class.java)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, g, 0))
    val h = hc[JavaX::class.java]
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, h, 0))
    val i = object : KtIntent(hc, JavaX::class.java), Runnable { override fun run() {} }
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, i, 0))
    val j = object : KtIntent(k = JavaX::class.java, c = hc) {}
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, j, 0))
    val k = make(k = JavaX::class.java, c = hc)
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, k, 0))
    val l = with(hc) { Intent(this, JavaX::class.java) }
    b(hc).setContentIntent(PendingIntent.getBroadcast(hc, 0, l, 0))
}
