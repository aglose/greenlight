package app.pkg

import android.app.PendingIntent
import android.content.Context
import android.content.Intent

fun mk(ctx: Context, intent: Intent) {
    PendingIntent.getActivity(ctx, 0, intent, 0)
    PendingIntent.getBroadcast(ctx, 0, intent, PendingIntent.FLAG_ONE_SHOT)
    PendingIntent.getService(ctx, 0, intent, PendingIntent.FLAG_IMMUTABLE)
}
