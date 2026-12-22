package test.pkg

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

lateinit var sc: Context
private fun b(c: Context) = NotificationCompat.Builder(c, "ch")

class CtorVar(private val ctx: Context, var held: PendingIntent = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0), var act: PendingIntent = PendingIntent.getActivity(ctx, 0, Intent("x"), 0)) {
    init {
        b(ctx).setContentIntent(held)
        b(ctx).setContentIntent(act)
        held = PendingIntent.getActivity(ctx, 0, Intent("x"), 0)
        act = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)
        b(ctx).setContentIntent(held)
        b(ctx).setContentIntent(act)
        b(ctx).setContentIntent(this.held)
    }

    init {
        b(ctx).setContentIntent(held)
        b(ctx).setContentIntent(act)
    }

    fun f() {
        held = PendingIntent.getActivity(ctx, 0, Intent("x"), 0)
        b(ctx).setContentIntent(held)
        this.held = PendingIntent.getActivity(ctx, 0, Intent("x"), 0)
        b(ctx).setContentIntent(this.held)
    }
}

class CtorVar2(private val ctx: Context, var held: PendingIntent = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)) {
    init {
        this.held = PendingIntent.getActivity(ctx, 0, Intent("x"), 0)
    }

    init {
        b(ctx).setContentIntent(held)
    }
}

class NoPrimary {
    private val own = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)

    init {
        b(sc).setContentIntent(PendingIntent.getBroadcast(sc, 0, Intent("x"), 0))
        b(sc).setContentIntent(own)
        val p = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
        b(sc).setContentIntent(p)
    }

    constructor(a: Int) {
        b(sc).setContentIntent(PendingIntent.getBroadcast(sc, a, Intent("x"), 0))
    }

    constructor(a: String, p: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
        b(sc).setContentIntent(p).setContentTitle(a)
    }
}

class OneSecondary {
    init {
        b(sc).setContentIntent(PendingIntent.getBroadcast(sc, 0, Intent("x"), 0))
    }

    constructor(a: Int) {
        println(a)
    }
}

object Singleton {
    private val own = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)

    init {
        b(sc).setContentIntent(PendingIntent.getBroadcast(sc, 0, Intent("x"), 0))
        val p = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
        b(sc).setContentIntent(p)
        b(sc).setContentIntent(own)
    }
}

class Comp {
    companion object {
        private val own = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)

        init {
            b(sc).setContentIntent(PendingIntent.getBroadcast(sc, 0, Intent("x"), 0))
            val p = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
            b(sc).setContentIntent(p)
            b(sc).setContentIntent(own)
        }
    }

    init {
        b(sc).setContentIntent(Companion.own)
        b(sc).setContentIntent(Comp.own)
        b(sc).setContentIntent(Comp.Companion.own)
    }
}

enum class Entry(val pi: PendingIntent = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)) {
    A {
        private val own = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
        override fun f() { b(sc).setContentIntent(own) }
        init { b(sc).setContentIntent(own) }
    },
    B;

    private val inEnum = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
    open fun f() {
        b(sc).setContentIntent(pi)
        b(sc).setContentIntent(inEnum)
    }

    init {
        b(sc).setContentIntent(PendingIntent.getBroadcast(sc, 0, Intent("x"), 0))
    }
}

fun anonymousObject() {
    object : Runnable {
        private val own = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
        init {
            b(sc).setContentIntent(own)
            val p = PendingIntent.getBroadcast(sc, 0, Intent("x"), 0)
            b(sc).setContentIntent(p)
        }
        override fun run() {}
    }.run()
}
