package test.pkg

import android.app.PendingIntent
import android.app.PendingIntent.getActivity as getBroadcast
import android.app.PendingIntent.getBroadcast as makeBroadcast
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

class Shapes(private val ctx: Context, private val flag: Boolean, private val getService: () -> PendingIntent) {
    private val intent = Intent("x")

    fun labels() {
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(label@ pi)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(label@ PendingIntent.getBroadcast(ctx, 0, intent, 0))
        val labeled = label@ PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(labeled)
    }

    fun annotations() {
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(@Suppress("x") pi)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(@Suppress("x") PendingIntent.getBroadcast(ctx, 0, intent, 0))
        val annotated = @Suppress("x") PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(annotated)
    }

    fun backticks() {
        var pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").`setContentIntent`(`pi`)
        `pi` = PendingIntent.getActivity(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    /** The name written at the call decides, an alias too; of a call given directly also what it resolves to. */
    fun aliases() {
        val activity = getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(activity)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(getBroadcast(ctx, 0, intent, 0))
        val broadcast = makeBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(broadcast)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(makeBroadcast(ctx, 0, intent, 0))
    }

    fun functionTyped() {
        val pi = getService()
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(getService())
    }

    fun safeCall() {
        val builder: NotificationCompat.Builder? = NotificationCompat.Builder(ctx, "ch")
        builder?.setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))?.build()
    }

    /** lint visits the condition of a `do … while` before its body. */
    fun doWhile() {
        var pi = PendingIntent.getActivity(ctx, 0, intent, 0)
        do {
            pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        } while (run { NotificationCompat.Builder(ctx, "ch").setContentIntent(pi); flag })
        var second = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        do {
            NotificationCompat.Builder(ctx, "ch").setContentIntent(second)
        } while (run { second = PendingIntent.getActivity(ctx, 0, intent, 0); flag })
        var third = PendingIntent.getActivity(ctx, 0, intent, 0)
        do {
            third = PendingIntent.getBroadcast(ctx, 0, intent, 0)
            NotificationCompat.Builder(ctx, "ch").setContentIntent(third)
        } while (flag)
    }

    fun nestedAssignment() {
        var pi: PendingIntent? = null
        pi = run { pi = PendingIntent.getBroadcast(ctx, 0, intent, 0); null }
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    /** lint visits the properties of a class before its functions. */
    fun localClass() {
        var pi: PendingIntent? = null
        object : Runnable {
            override fun run() { pi = PendingIntent.getActivity(ctx, 0, intent, 0) }
            val property = run { pi = PendingIntent.getBroadcast(ctx, 0, intent, 0) }
        }
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }
}
