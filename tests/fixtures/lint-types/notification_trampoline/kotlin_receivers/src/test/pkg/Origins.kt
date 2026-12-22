package test.pkg

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

private val app: Context = TODO()
private val topIntent = Intent(app, LaunchingReceiver::class.java)
val publicTopIntent = Intent(app, LaunchingReceiver::class.java)

class Origins(private val ctx: Context, private val flag: Boolean) {
    private val fieldIntent = Intent(ctx, LaunchingReceiver::class.java)
    val publicIntent = Intent(ctx, LaunchingReceiver::class.java)
    private var varIntent = Intent(ctx, LaunchingReceiver::class.java)
    private val lazyIntent by lazy { Intent(ctx, LaunchingReceiver::class.java) }
    private val getterIntent get() = Intent(ctx, LaunchingReceiver::class.java)
    private lateinit var lateIntent: Intent

    fun field() {
        val pi = PendingIntent.getBroadcast(ctx, 0, fieldIntent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun publicField() {
        val pi = PendingIntent.getBroadcast(ctx, 0, publicIntent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun varField() {
        val pi = PendingIntent.getBroadcast(ctx, 0, varIntent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun lazyField() {
        val pi = PendingIntent.getBroadcast(ctx, 0, lazyIntent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun getterField() {
        val pi = PendingIntent.getBroadcast(ctx, 0, getterIntent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun lateField() {
        lateIntent = Intent(ctx, LaunchingReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, lateIntent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun thisField() {
        val pi = PendingIntent.getBroadcast(ctx, 0, this.fieldIntent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun top() {
        val pi = PendingIntent.getBroadcast(ctx, 0, topIntent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun publicTop() {
        val pi = PendingIntent.getBroadcast(ctx, 0, publicTopIntent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun deferred() {
        val intent: Intent
        intent = Intent(ctx, LaunchingReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun branches() {
        val intent: Intent
        if (flag) {
            intent = Intent(ctx, LaunchingReceiver::class.java)
        } else {
            intent = Intent("x")
        }
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun ifExpression() {
        val intent = if (flag) Intent(ctx, LaunchingReceiver::class.java) else Intent("x")
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun lambda() {
        val intent = Intent(ctx, LaunchingReceiver::class.java)
        listOf(1).forEach {
            val pi = PendingIntent.getBroadcast(ctx, it, intent, 0)
            NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
        }
    }

    fun varReassigned() {
        var intent = Intent("x")
        intent = Intent(ctx, LaunchingReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun reassignedLater() {
        var intent = Intent("x")
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        intent = Intent(ctx, LaunchingReceiver::class.java)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun parameter(intent: Intent = Intent(ctx, LaunchingReceiver::class.java)) {
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun copy() {
        val first = Intent(ctx, LaunchingReceiver::class.java)
        val intent = first
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun parens() {
        val intent = (Intent(ctx, (LaunchingReceiver::class.java)))
        val pi = (PendingIntent.getBroadcast(ctx, 0, (intent), 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent((pi))
    }

    fun classVariable() {
        val cls = LaunchingReceiver::class.java
        val intent = Intent(ctx, cls)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun castClass() {
        val intent = Intent(ctx, LaunchingReceiver::class.java as Class<*>)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun also() {
        val intent = Intent(ctx, LaunchingReceiver::class.java).also { println(it) }
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun setAction() {
        val intent = Intent(ctx, LaunchingReceiver::class.java).setAction("x")
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun setClass() {
        val intent = Intent().setClass(ctx, LaunchingReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun nullable() {
        val intent: Intent? = Intent(ctx, LaunchingReceiver::class.java)
        val pi = PendingIntent.getBroadcast(ctx, 0, intent!!, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    fun helper() {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pending())
    }

    private fun pending(): PendingIntent {
        val intent = Intent(ctx, LaunchingReceiver::class.java)
        return PendingIntent.getBroadcast(ctx, 0, intent, 0)
    }

    fun expressionHelper() {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pendingExpression())
    }

    private fun pendingExpression() = PendingIntent.getBroadcast(ctx, 0, fieldIntent, 0)

    fun helperIntent() {
        val intent = makeIntent()
        val pi = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }

    private fun makeIntent() = Intent(ctx, LaunchingReceiver::class.java)

    fun activities() {
        val intent = Intent(ctx, LaunchingReceiver::class.java)
        val pi = PendingIntent.getActivities(ctx, 0, arrayOf(intent), 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pi)
    }
}
