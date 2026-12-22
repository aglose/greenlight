@file:JvmMultifileClass
@file:JvmName("Multi")

package other.pkg

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

lateinit var mc: Context
private val inMulti = PendingIntent.getBroadcast(mc, 0, Intent("x"), 0)

fun multi() {
    NotificationCompat.Builder(mc, "x").setContentIntent(inMulti)
    val p = PendingIntent.getBroadcast(mc, 0, Intent("x"), 0)
    NotificationCompat.Builder(mc, "x").setContentIntent(p)
}
