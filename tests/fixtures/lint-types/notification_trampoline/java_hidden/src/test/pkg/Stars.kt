package test.pkg

import android.app.PendingIntent
import android.app.admin.*
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import third.pkg.*

class Stars(private val ctx: Context) {
    fun kotlinClass() {
        val intent = Intent(ctx, Alarm::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }

    fun libraryClass() {
        val intent = Intent(ctx, DeviceAdminReceiver::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }

    fun notHidden() {
        val intent = Intent(ctx, KotlinAlarm::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }

    fun qualified() {
        val intent = Intent(ctx, third.pkg.Alarm::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }

    fun aliasOfJava() {
        val intent = Intent(ctx, JavaAlias::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }
}
