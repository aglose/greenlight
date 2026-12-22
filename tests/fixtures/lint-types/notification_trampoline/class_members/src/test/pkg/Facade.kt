@file:JvmMultifileClass
@file:JvmName("Zoned")

package test.pkg

import android.app.PendingIntent
import android.content.Intent
import androidx.core.app.NotificationCompat

private val javaIntent = Intent(ic, JavaX::class.java)
private val kotlinIntent = Intent("x")

private fun multi(p: PendingIntent = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)) {
    NotificationCompat.Builder(ic, "x").setContentIntent(p)
    NotificationCompat.Builder(ic, "x").setContentIntent(PendingIntent.getBroadcast(ic, 0, javaIntent, 0))
    NotificationCompat.Builder(ic, "x").setContentIntent(PendingIntent.getBroadcast(ic, 0, kotlinIntent, 0))
}

class InMulti2 {
    private val own = PendingIntent.getBroadcast(ic, 0, Intent("x"), 0)
    fun f() { NotificationCompat.Builder(ic, "x").setContentIntent(own) }
}
