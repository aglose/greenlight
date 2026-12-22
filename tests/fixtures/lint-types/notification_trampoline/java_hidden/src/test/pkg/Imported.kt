package test.pkg

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import third.pkg.Alarm
import test.pkg.Alarm as Hidden

class Imported(private val ctx: Context) {
    fun explicit() {
        val intent = Intent(ctx, Alarm::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
        val nested = Intent(ctx, Alarm.Nested::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, nested, 0))
    }

    fun aliased() {
        val intent = Intent(ctx, Hidden::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, intent, 0))
    }
}

class Inherited : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {}
}

class Host : JavaHost() {
    /** The class nested in the Java superclass, not the one above. */
    fun nestedInSuperclass() {
        val intent = Intent(this, Inherited::class.java)
        NotificationCompat.Builder(this, "ch").setContentIntent(PendingIntent.getBroadcast(this, 0, intent, 0))
    }

    fun fieldOfSuperclass() {
        NotificationCompat.Builder(this, "ch").setContentIntent(PendingIntent.getBroadcast(this, 0, javaField, 0))
    }
}
