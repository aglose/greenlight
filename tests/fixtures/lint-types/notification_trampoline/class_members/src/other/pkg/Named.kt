@file:JvmName("Named")

package other.pkg

import android.app.PendingIntent
import android.content.Intent
import androidx.core.app.NotificationCompat

private val inNamed = PendingIntent.getBroadcast(mc, 0, Intent("x"), 0)

fun named() {
    NotificationCompat.Builder(mc, "x").setContentIntent(inNamed)
}
