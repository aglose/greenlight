package test.pkg

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

lateinit var ic: Context
private fun b(c: Context) = NotificationCompat.Builder(c, "ch")

enum class E {
    A {
        private val own = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
        init {
            b(ic).setContentIntent(PendingIntent.getBroadcast(ic, 0, Intent("x"), 0))
            val p = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
            b(ic).setContentIntent(p)
            b(ic).setContentIntent(own)
        }
        val inProperty = b(ic).setContentIntent(PendingIntent.getBroadcast(ic, 0, Intent("x"), 0))
        val inDelegate by lazy { b(ic).setContentIntent(PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)) }
        val inDelegate2 by lazy { val p = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0); b(ic).setContentIntent(p) }
    }
}

class OwnParam(p: PendingIntent) {
    private val p = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    init { b(ic).setContentIntent(p) }
    init { b(ic).setContentIntent(this.p) }
    fun f() { b(ic).setContentIntent(p) }
}

class AllDefaults(val p: PendingIntent = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)) {
    init { b(ic).setContentIntent(p) }
    init { b(ic).setContentIntent(PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)) }
}

class InitOrder(var held: PendingIntent = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)) {
    private val pad = 0
    val before = run { held = PendingIntent.getActivity(ic, 0, Intent("x"), 0); 1 }
    init { b(ic).setContentIntent(held) }
    fun g() { held = PendingIntent.getActivity(ic, 0, Intent("x"), 0) }
}

class InitOrder2(var held: PendingIntent = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)) {
    init { b(ic).setContentIntent(held) }
    init { listOf(1).forEach { _ -> held = PendingIntent.getActivity(ic, 0, Intent("x"), 0) } }
    init { b(ic).setContentIntent(held) }
}

class InitOrder3(ctx: Context, var held: PendingIntent = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)) {
    init {
        val other = InitOrder3(ctx)
        other.held = PendingIntent.getActivity(ctx, 0, Intent("x"), 0)
        b(ctx).setContentIntent(held)
    }
    init {
        val held = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)
        b(ctx).setContentIntent(held)
    }
}

class SecondaryVar(private val ctx: Context, var held: PendingIntent = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)) {
    constructor(ctx: Context, n: Int) : this(ctx) {
        println(n)
        held = PendingIntent.getActivity(ctx, 0, Intent("x"), 0)
        b(ctx).setContentIntent(held)
    }

    constructor(ctx: Context, n: String, held: PendingIntent = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)) : this(ctx) {
        println(n)
        b(ctx).setContentIntent(held)
        b(ctx).setContentIntent(this.held)
    }
}

@JvmInline
value class V(private val pi: PendingIntent = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)) {
    fun f() { b(ic).setContentIntent(pi) }
    fun g() { b(ic).setContentIntent(this.pi) }
    init { b(ic).setContentIntent(pi) }
    val h get() = b(ic).setContentIntent(pi)
    companion object {
        private val own = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
        fun f() { b(ic).setContentIntent(own) }
    }
}

class Fields {
    companion object {
        private val own = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
        @JvmStatic private val static = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
        @JvmStatic fun f() {
            b(ic).setContentIntent(own)
            b(ic).setContentIntent(static)
        }
    }
    @JvmSynthetic private val synthetic = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    @Deprecated("x", level = DeprecationLevel.HIDDEN) private val hidden = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    @Volatile private var volatile = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    @Transient private var transient = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    private val `in` = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    @get:JvmName("other") private val named = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    private final val fin = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    private var isIt: PendingIntent = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    fun f() {
        b(ic).setContentIntent(synthetic)
        b(ic).setContentIntent(hidden)
        b(ic).setContentIntent(volatile)
        b(ic).setContentIntent(transient)
        b(ic).setContentIntent(`in`)
        b(ic).setContentIntent(named)
        b(ic).setContentIntent(fin)
        b(ic).setContentIntent(isIt)
        isIt = PendingIntent.getActivity(ic, 0, Intent("x"), 0)
        run { b(ic).setContentIntent(isIt) }
        run { b(ic).setContentIntent(this@Fields.isIt) }
    }
    fun Any.g(other: Fields?) {
        b(ic).setContentIntent(fin)
        b(ic).setContentIntent(other!!.fin)
        b(ic).setContentIntent(other?.fin)
        b(ic).setContentIntent((other as Fields).fin)
        b(ic).setContentIntent(Fields().fin)
        b(ic).setContentIntent(Fields().apply { println(this) }.fin)
    }
}

interface HasCompanion {
    companion object {
        private val own = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
        fun f() { b(ic).setContentIntent(own) }
    }
    private val g get() = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    fun f() { b(ic).setContentIntent(g) }
    private fun h(p: PendingIntent = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)) { b(ic).setContentIntent(p) }
}

data object Dob {
    private val own = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    fun f() { b(ic).setContentIntent(own) }
}

annotation class An { companion object { private val own = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0); fun f() { b(ic).setContentIntent(own) } } }
