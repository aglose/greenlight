package test.pkg

import android.app.PendingIntent
import android.content.Intent
import androidx.core.app.NotificationCompat
import third.pkg.*
import third.pkg.AliasedInPackage

typealias HiddenAlias = Al

fun aliases() {
    val a = Intent(hc, HiddenAlias::class.java)
    NotificationCompat.Builder(hc, "x").setContentIntent(PendingIntent.getBroadcast(hc, 0, a, 0))
    val b = Intent(hc, AliasedInPackage::class.java)
    NotificationCompat.Builder(hc, "x").setContentIntent(PendingIntent.getBroadcast(hc, 0, b, 0))
}
