package test.pkg

import android.app.PendingIntent
import android.app.PendingIntent.getBroadcast
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import androidx.core.app.PendingIntentCompat

class Pending(private val ctx: Context, private val flag: Boolean) {
    private val intent = Intent("x")
    private val field = PendingIntent.getBroadcast(ctx, 0, intent, 0)

    fun lambda() {
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        listOf(1).forEach { _ -> NotificationCompat.Builder(ctx, "ch").setContentIntent(pi) }
    }

    fun lambdaVar() {
        var pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        listOf(1).forEach { _ -> NotificationCompat.Builder(ctx, "ch").setContentIntent(pi) }
        pi = PendingIntent.getActivity(ctx, 0, intent, 0)
    }

    fun assignedInLambda() {
        var pi: PendingIntent? = null
        listOf(1).forEach { _ -> pi = PendingIntent.getBroadcast(ctx, 0, intent, 0) }
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun localFunction() {
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        fun show() {
            NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
        }
        show()
    }

    fun objectLiteral() {
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        object : Runnable {
            override fun run() {
                NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
            }
        }.run()
    }

    fun reassignedToActivity() {
        var pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        pi = PendingIntent.getActivity(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun reassignedInBranch() {
        var pi = PendingIntent.getActivity(ctx, 0, intent, 0)
        if (flag) pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun branches() {
        val pi: PendingIntent
        if (flag) {
            pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        } else {
            pi = PendingIntent.getActivity(ctx, 0, intent, 0)
        }
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun ifExpression() {
        val pi = if (flag) PendingIntent.getBroadcast(ctx, 0, intent, 0) else null
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun direct() {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getService(ctx, 0, intent, 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent(getBroadcast(ctx, 0, intent, 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0)!!)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0).also { println(it) })
        NotificationCompat.Builder(ctx, "ch").setContentIntent(if (flag) PendingIntent.getBroadcast(ctx, 0, intent, 0) else null)
    }

    fun implicitReceiver() {
        NotificationCompat.Builder(ctx, "ch").apply {
            setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
            setFullScreenIntent(PendingIntent.getService(ctx, 0, intent, 0), true)
        }
        val builder = NotificationCompat.Builder(ctx, "ch")
        builder.setContentIntent(PendingIntent.getForegroundService(ctx, 0, intent, 0))
        builder
            .setSilent(true)
            .setContentIntent(
                PendingIntent.getService(ctx, 0, intent, 0),
            )
    }

    fun compat() {
        val pi = PendingIntentCompat.getBroadcast(ctx, 0, intent, 0, false)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntentCompat.getBroadcast(ctx, 0, intent, 0, false))
    }

    fun fields() {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(field)
    }

    fun nullable() {
        val pi: PendingIntent? = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi!!)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi ?: return)
        if (pi != null) NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun parameter(pi: PendingIntent = PendingIntent.getBroadcast(ctx, 0, intent, 0)) {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun shadowed() {
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        run {
            val pi = PendingIntent.getActivity(ctx, 0, intent, 0)
            NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
        }
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun loop() {
        var pi = PendingIntent.getActivity(ctx, 0, intent, 0)
        while (flag) {
            NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
            pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        }
    }

    private val inInitializer = run {
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    init {
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    init {
        var pi: PendingIntent? = null
        pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }
}
