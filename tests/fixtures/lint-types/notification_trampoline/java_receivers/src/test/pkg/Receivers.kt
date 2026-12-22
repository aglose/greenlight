package test.pkg

import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.IBinder

class LaunchingReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        context.startActivity(Intent())
    }
}

class SafeReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        println("nothing")
    }
}

abstract class InheritingBase : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        context.startActivity(Intent())
    }
}

class InheritingReceiver : InheritingBase()

class LaunchingService : Service() {
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        startActivity(Intent())
        return START_NOT_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null
}
