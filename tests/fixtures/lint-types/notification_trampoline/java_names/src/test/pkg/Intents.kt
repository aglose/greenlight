package test.pkg

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

private fun b(c: Context) = NotificationCompat.Builder(c, "ch")

class KotlinX : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {}
}

class Inherited : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {}
}

operator fun Intent.plus(other: Intent): Intent = other
operator fun PendingIntent.plus(other: PendingIntent): PendingIntent = other

class Intents(private val ctx: Context, var held: Intent = Intent("x"), var plain: Intent = Intent("y")) {
    init {
        held = Intent(ctx, JavaX::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, held, 0))
    }

    init {
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, held, 0))
        this.plain = Intent(ctx, JavaX::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, plain, 0))
    }

    fun member() {
        held = Intent(ctx, JavaX::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, held, 0))
    }

    fun destructured() {
        var (intent, code) = Intent("x") to 1
        intent = Intent(ctx, JavaX::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, code, intent, 0))
    }

    fun destructuredKotlin() {
        var (intent, code) = Intent("x") to 1
        intent = Intent(ctx, KotlinX::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, code, intent, 0))
    }

    fun objectLiteral() {
        val intent = object : Intent(ctx, JavaX::class.java) {}
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
        val kotlin = object : Intent(ctx, KotlinX::class.java) {}
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, kotlin, 0))
        val none = object : Intent("x") {}
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, none, 0))
    }

    fun defaultImports() {
        val intent = Intent(ctx, Process::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
        val second = Intent(ctx, Result::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, second, 0))
        val third = Intent(ctx, Thread::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, third, 0))
    }

    fun plusAssign() {
        var intent = Intent("x")
        intent += Intent(ctx, JavaX::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
        var pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        pi += PendingIntent.getActivity(ctx, 0, intent, 0)
        b(ctx).setContentIntent(pi)
        var third = PendingIntent.getActivity(ctx, 0, intent, 0)
        third += PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)
        b(ctx).setContentIntent(third)
    }

    fun whenSubject(n: Int) {
        when (val intent = Intent(ctx, JavaX::class.java)) {
            else -> b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, n, intent, 0))
        }
        when (val pi = PendingIntent.getBroadcast(ctx, n, Intent("x"), 0)) {
            else -> b(ctx).setContentIntent(pi)
        }
    }

    fun qualifiedClass() {
        val intent = Intent(ctx, test.pkg.JavaX::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
        val kotlin = Intent(ctx, test.pkg.KotlinX::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, kotlin, 0))
    }

    fun assignedInExpression() {
        var intent = Intent("x")
        listOf(1).forEach { _ -> intent = Intent(ctx, JavaX::class.java) }
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }

    fun setterParameter(intent: Intent) {
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }
}

class WithCompanion(private val ctx: Context) {
    companion object : JavaBase()

    fun nested() {
        val intent = Intent(ctx, Inherited::class.java)
        b(ctx).setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }
}
