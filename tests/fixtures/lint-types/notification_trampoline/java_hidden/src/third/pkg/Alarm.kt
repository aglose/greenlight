package third.pkg

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** `test.pkg.Alarm`, a Java class, hides this one from a star import there. */
class Alarm : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {}

    class Nested : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {}
    }
}

class KotlinAlarm : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {}
}

typealias JavaAlias = test.pkg.Alarm
