package test.pkg

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

typealias AliasedReceiver = LaunchingReceiver

object ObjectReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        context.startActivity(Intent())
    }
}

private class PrivateReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        context.startActivity(Intent())
    }
}

class Shapes(private val ctx: Context) {
    class Nested : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            context.startActivity(Intent())
        }
    }

    inner class Inner : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            context.startActivity(Intent())
        }
    }

    fun aliased() {
        val intent = Intent(ctx, AliasedReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun objects() {
        val intent = Intent(ctx, ObjectReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun privates() {
        val intent = Intent(ctx, PrivateReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun nested() {
        val intent = Intent(ctx, Nested::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun inner() {
        val intent = Intent(ctx, Inner::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun local() {
        class Local : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                context.startActivity(Intent())
            }
        }
        val intent = Intent(ctx, Local::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun fourArgs() {
        val intent = Intent("a", null, ctx, LaunchingReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun classVariable() {
        val cls = LaunchingReceiver::class
        val intent = Intent(ctx, cls.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun <T : BroadcastReceiver> generic(c: Class<T>) {
        val intent = Intent(ctx, c)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    inline fun <reified T : BroadcastReceiver> reified(context: Context) {
        val intent = Intent(context, T::class.java)
        val pi = PendingIntent.getBroadcast(context, 0, intent, 0)
        NotificationCompat.Builder(context, "ch").setContentIntent(pi)
    }

    fun javaObjectType() {
        val intent = Intent(ctx, LaunchingReceiver::class.javaObjectType)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }
}
