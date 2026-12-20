package fixture.registered2

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import androidx.activity.ComponentActivity

// paired: the undo name is in the file
class Paired : ComponentActivity() {
    private val r = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) {}
    }

    override fun onStart() {
        super.onStart()
        registerReceiver(r, IntentFilter("x"), Context.RECEIVER_NOT_EXPORTED)
    }

    override fun onStop() {
        unregisterReceiver(r)
        super.onStop()
    }
}
