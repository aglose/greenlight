package fixture.awaitclose

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.net.ConnectivityManager
import android.net.Network
import androidx.core.content.ContextCompat
import androidx.lifecycle.LiveData
import androidx.lifecycle.Observer
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.channelFlow

fun net(cm: ConnectivityManager): Flow<Network> = callbackFlow {
    val cb = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            trySend(network)
        }
    }
    cm.registerDefaultNetworkCallback(cb)
    awaitClose()
}

fun ticks(ctx: Context): Flow<Intent> = callbackFlow {
    val r = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) {
            trySend(i)
        }
    }
    ContextCompat.registerReceiver(ctx, r, IntentFilter(Intent.ACTION_TIME_TICK), ContextCompat.RECEIVER_NOT_EXPORTED)
    awaitClose { }
}

fun light(sm: SensorManager): Flow<Float> = callbackFlow {
    val l = object : SensorEventListener {
        override fun onSensorChanged(e: SensorEvent) {
            trySend(e.values[0])
        }

        override fun onAccuracyChanged(s: Sensor, a: Int) {}
    }
    if (sm.registerListener(l, sm.getDefaultSensor(Sensor.TYPE_LIGHT), SensorManager.SENSOR_DELAY_UI)) {
        awaitClose { /* nothing */ }
    }
}

fun <T> LiveData<T>.asFlowLeaky(): Flow<T> = channelFlow {
    val o = Observer<T> { trySend(it) }
    observeForever(o)
    awaitClose()
}

fun data(ctx: Context): Flow<Intent> = callbackFlow {
    val r = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) {
            trySend(i)
        }
    }
    ctx.registerReceiver(r, IntentFilter("a"), Context.RECEIVER_NOT_EXPORTED)
    awaitClose()
}

fun nested(ctx: Context, cm: ConnectivityManager): Flow<Network> = callbackFlow {
    val cb = ConnectivityManager.NetworkCallback()
    try {
        ctx.run { cm.registerDefaultNetworkCallback(cb) }
    } catch (e: SecurityException) {
        close(e)
    }
    awaitClose()
}

// A safe call: the suggested undo keeps it (`cm?.unregisterNetworkCallback(cb)`).
fun nullable(cm: ConnectivityManager?): Flow<Network> = callbackFlow {
    val cb = ConnectivityManager.NetworkCallback()
    cm?.registerDefaultNetworkCallback(cb)
    awaitClose()
}

// A smart cast: no suggested edit (it need not hold in `awaitClose`'s block).
fun smartCast(cm: ConnectivityManager?): Flow<Network> = callbackFlow {
    val cb = ConnectivityManager.NetworkCallback()
    if (cm != null) cm.registerDefaultNetworkCallback(cb)
    awaitClose()
}
