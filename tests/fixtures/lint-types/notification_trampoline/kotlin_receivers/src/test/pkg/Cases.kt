package test.pkg

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

class Cases(private val ctx: Context) {
    fun launching() {
        val intent = Intent(ctx, LaunchingReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun safe() {
        val intent = Intent(ctx, SafeReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun inheriting() {
        val intent = Intent(ctx, InheritingReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun service() {
        val intent = Intent(ctx, LaunchingService::class.java)
        val pi = PendingIntent.getService(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setFullScreenIntent(pi, true)
    }

    fun action() {
        val intent = Intent(ctx, LaunchingReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").addAction(0, "x", pi)
    }
}
