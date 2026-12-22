package test.pkg

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

private fun b(c: Context) = NotificationCompat.Builder(c, "ch")

fun one(rc: Context, flag: Boolean) {
    var bb = PendingIntent.getActivity(rc, 0, Intent("x"), 0)
    if (flag) return else bb = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    b(rc).setContentIntent(bb)
}

fun two(rc: Context, flag: Boolean) {
    @Suppress("x") var bb = PendingIntent.getActivity(rc, 0, Intent("x"), 0)
    bb = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    b(rc).setContentIntent(bb)
}

fun three(rc: Context, flag: Boolean) {
    var bb = PendingIntent.getActivity(rc, 0, Intent("x"), 0)
    l@ bb = PendingIntent.getActivity(rc, 0, Intent("x"), 0)
    b(rc).setContentIntent(bb)
    bb = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    b(rc).setContentIntent(bb)
}

fun four(rc: Context, flag: Boolean) {
    var bb = PendingIntent.getActivity(rc, 0, Intent("x"), 0)
    @Suppress("x") bb = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    b(rc).setContentIntent(bb)
}

fun five(rc: Context, flag: Boolean) {
    var bb = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    l@ bb = PendingIntent.getActivity(rc, 0, Intent("x"), 0)
    b(rc).setContentIntent(bb)
}

fun six(rc: Context, flag: Boolean) {
    var bb = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    @Suppress("x") bb = PendingIntent.getActivity(rc, 0, Intent("x"), 0)
    b(rc).setContentIntent(bb)
}
fun seven(rc: Context, flag: Boolean) {
    var bb = PendingIntent.getBroadcast(rc, 0, Intent("x"), 0)
    while (flag) { println(run { bb = PendingIntent.getActivity(rc, 0, Intent("x"), 0); flag }) }
    b(rc).setContentIntent(bb)
}
