package test.pkg

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

lateinit var sc: Context
private fun b(c: Context) = NotificationCompat.Builder(c, "ch")
private fun pi(): PendingIntent = TODO()

interface Shows {
    val fromInterface: PendingIntent
    fun show(ctx: Context, pi: PendingIntent = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)) {
        b(ctx).setContentIntent(pi)
    }
    fun abstractShow(ctx: Context, pi: PendingIntent = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0))
}

class Overrides(override val fromInterface: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) : Shows {
    override fun abstractShow(ctx: Context, pi: PendingIntent) {
        b(ctx).setContentIntent(pi)
        b(ctx).setContentIntent(fromInterface)
    }
}

data class Data(val pi: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0), val n: Int = 0) {
    fun f() {
        b(sc).setContentIntent(pi)
        b(sc).setContentIntent(this.pi)
    }
}

@JvmInline
value class Value(val pi: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
    fun f() {
        b(sc).setContentIntent(pi)
    }

    fun g(p: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
        b(sc).setContentIntent(p)
        val q = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
        b(sc).setContentIntent(q)
    }
}

open class Parent(open val opened: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0), protected val prot: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0), @JvmField val field: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0))

class Child : Parent() {
    fun f() {
        b(sc).setContentIntent(opened)
        b(sc).setContentIntent(prot)
        b(sc).setContentIntent(field)
        b(sc).setContentIntent(super.opened)
    }
}

class Private private constructor(val pi: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
    fun f() { b(sc).setContentIntent(pi) }
    fun Data.g() { b(sc).setContentIntent(pi) }
}

fun outside(data: Data, value: Value, shows: Shows, overrides: Overrides, child: Child, parent: Parent) {
    b(sc).setContentIntent(data.pi)
    b(sc).setContentIntent(value.pi)
    b(sc).setContentIntent(shows.fromInterface)
    b(sc).setContentIntent(overrides.fromInterface)
    b(sc).setContentIntent(child.opened)
    b(sc).setContentIntent(parent.opened)
    b(sc).setContentIntent(parent.field)
    val (pi, n) = data
    b(sc).setContentIntent(pi).setNumber(n)
    b(sc).setContentIntent(data.component1())
}

fun valueParam(v: Value, p: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
    b(sc).setContentIntent(p)
    val q = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
    b(sc).setContentIntent(q)
}

@Deprecated("x", level = DeprecationLevel.HIDDEN)
fun hidden(p: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
    b(sc).setContentIntent(p)
    val q = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
    b(sc).setContentIntent(q)
}

@JvmSynthetic
fun synthetic(p: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
    b(sc).setContentIntent(p)
}

suspend fun suspended(p: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
    b(sc).setContentIntent(p)
}

fun Context.extension(p: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
    b(sc).setContentIntent(p)
}

inline fun <reified T> reified(p: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
    NotificationCompat.Builder(sc, "x").setContentIntent(p)
}

@JvmOverloads
fun overloads(a: Int = 0, p: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
    b(sc).setContentIntent(p)
}

fun locals() {
    fun show(p: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
        b(sc).setContentIntent(p)
        val q = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
        b(sc).setContentIntent(q)
    }
    show()
    val anonymous = fun(c: Context) {
        val q = PendingIntent.getBroadcast(c, 0, Intent("x"), 0)
        b(c).setContentIntent(q)
    }
    anonymous(sc)
    var third: PendingIntent? = null
    fun set(n: Int = run { third = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0); 1 }) = n
    set()
    b(sc).setContentIntent(third)
    var fourth: PendingIntent? = null
    fun set2() { fourth = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0) }
    set2()
    b(sc).setContentIntent(fourth)
    class Local(val pi: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
        private val own = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
        fun f() {
            b(sc).setContentIntent(pi)
            b(sc).setContentIntent(own)
        }
        init {
            b(sc).setContentIntent(pi)
            b(sc).setContentIntent(own)
        }
    }
    b(sc).setContentIntent(Local().pi)
    var fifth: PendingIntent? by Delegate(null)
    fifth = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
    b(sc).setContentIntent(fifth)
    for (p in listOf(PendingIntent.getBroadcast(sc, 0, Intent("x"), 0))) b(sc).setContentIntent(p)
}

class Delegate(var v: PendingIntent?) {
    operator fun getValue(t: Any?, p: Any?): PendingIntent? = v
    operator fun setValue(t: Any?, p: Any?, n: PendingIntent?) { v = n }
}
