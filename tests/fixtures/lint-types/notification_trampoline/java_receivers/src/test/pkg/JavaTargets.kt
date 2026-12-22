package test.pkg

import android.app.Activity
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

class JavaTargets(private val ctx: Context) {
    fun launching() {
        val intent = Intent(ctx, JavaLaunching::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun safe() {
        val intent = Intent(ctx, JavaSafe::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun missing() {
        val intent = Intent(ctx, NoSuchReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun library() {
        val intent = Intent(ctx, android.app.admin.DeviceAdminReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun nested() {
        val intent = Intent(ctx, JavaLaunching.Nested::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun service() {
        val intent = Intent("a", null, ctx, JavaService::class.java)
        val pi = PendingIntent.getService(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setFullScreenIntent(pi, true)
    }

    fun inherited() {
        val intent = Intent(ctx, JavaInheriting::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun kotlinClass() {
        val intent = Intent(ctx, LaunchingReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun action() {
        val intent = Intent(ctx, JavaLaunching::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").addAction(0, "x", pi)
    }

    fun applied() {
        val intent = Intent(ctx, JavaLaunching::class.java).apply { action = "x" }
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun direct() {
        val pi = PendingIntent.getBroadcast(ctx, 0, Intent(ctx, JavaLaunching::class.java), 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun javaClassOf(other: JavaSafe) {
        val intent = Intent(ctx, other.javaClass)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }
}

class Host : Activity() {
    fun ownIntent() {
        val pi = PendingIntent.getBroadcast(this, 0, intent, 0)
        NotificationCompat.Builder(this, "ch").setContentIntent(pi)
    }
}

fun hostIntent(host: Activity) {
    val pi = PendingIntent.getBroadcast(host, 0, host.intent, 0)
    NotificationCompat.Builder(host, "ch").setContentIntent(pi)
}

fun elsewhere(ctx: Context, holder: Holder) {
    val first = PendingIntent.getBroadcast(ctx, 0, holder.fieldIntent, 0)
    NotificationCompat.Builder(ctx, "ch").setContentIntent(first)
    val second = PendingIntent.getBroadcast(ctx, 0, holder.intent, 0)
    NotificationCompat.Builder(ctx, "ch").setContentIntent(second)
}
