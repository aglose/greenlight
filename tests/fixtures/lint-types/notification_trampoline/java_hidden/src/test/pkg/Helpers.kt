package test.pkg

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

/** lint counts the receiver: four parameters, the third of them the `Intent`. */
fun Context.getBroadcast(code: Int, intent: Intent, flags: Int): PendingIntent = PendingIntent.getBroadcast(this, code, intent, flags)

suspend fun getBroadcast(c: Context, code: Int, intent: Intent): PendingIntent = PendingIntent.getBroadcast(c, code, intent, 0)

fun getService(c: Context, code: Int, intent: Intent, flags: Int): PendingIntent = PendingIntent.getService(c, code, intent, flags)

fun newIntent(c: Context, cls: Class<*>): Intent = Intent(c, cls)

class Helpers(private val ctx: Context, private val given: Intent = Intent(ctx, Alarm::class.java)) {
    fun extension() {
        val intent = Intent(ctx, Alarm::class.java)
        val pi = ctx.getBroadcast(0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    suspend fun suspended() {
        val intent = Intent(ctx, Alarm::class.java)
        val pi = getBroadcast(ctx, 0, intent)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun function() {
        val intent = Intent(ctx, Alarm::class.java)
        val pi = getService(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
        val named = getService(flags = 0, intent = intent, c = ctx, code = 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(named)
    }

    fun makesIntent() {
        val intent = newIntent(ctx, Alarm::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }

    fun parameter() {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, given, 0))
    }

    fun backticks() {
        var intent = Intent("x")
        `intent` = Intent(ctx, Alarm::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }

    fun parentheses() {
        var intent = Intent("x")
        (intent) = Intent(ctx, Alarm::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }

    /** What lint does not follow to the class. */
    fun notFollowed() {
        val intent = Intent(ctx, Alarm::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, label@ intent, 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent!!, 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent as Intent, 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent.setAction("x"), 0))
        val labeled = Intent(ctx, label@ Alarm::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, labeled, 0))
    }
}
