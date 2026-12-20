package fixture.effectleak

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.net.ConnectivityManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LiveData
import androidx.lifecycle.Observer
import androidx.lifecycle.compose.LocalLifecycleOwner

fun log(x: Any?) {}

@Composable
fun Lifecycle1(owner: LifecycleOwner = LocalLifecycleOwner.current) {
    DisposableEffect(owner) {
        owner.lifecycle.addObserver(LifecycleEventObserver { _, e -> log(e) })
        onDispose { }
    }
}

@Composable
fun Live(data: LiveData<Int>) {
    DisposableEffect(data) {
        val o = Observer<Int> { log(it) }
        data.observeForever(o)
        onDispose {}
    }
}

@Composable
fun Net(cm: ConnectivityManager) {
    DisposableEffect(cm) {
        cm.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {})
        onDispose { /* TODO */ }
    }
}

@Composable
fun Receiver(ctx: Context) {
    DisposableEffect(ctx) {
        val r = object : BroadcastReceiver() {
            override fun onReceive(c: Context, i: Intent) {}
        }
        ctx.applicationContext.registerReceiver(r, IntentFilter("x"), Context.RECEIVER_NOT_EXPORTED)
        onDispose { }
    }
}

@Composable
fun Light(sm: SensorManager, enabled: Boolean) {
    DisposableEffect(sm, enabled) {
        val l = object : SensorEventListener {
            override fun onSensorChanged(e: SensorEvent) {}
            override fun onAccuracyChanged(s: Sensor, a: Int) {}
        }
        if (enabled) sm.registerListener(l, sm.getDefaultSensor(Sensor.TYPE_LIGHT), SensorManager.SENSOR_DELAY_UI)
        onDispose {}
    }
}

@Composable
fun FromLocals() {
    val context = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    DisposableEffect(context, lifecycle) {
        val observer = LifecycleEventObserver { _, e -> log(e) }
        lifecycle.addObserver(observer)
        val sm = context.getSystemService(SensorManager::class.java)
        val l = object : SensorEventListener {
            override fun onSensorChanged(e: SensorEvent) {}
            override fun onAccuracyChanged(s: Sensor, a: Int) {}
        }
        sm.registerListener(l, sm.getDefaultSensor(Sensor.TYPE_LIGHT), SensorManager.SENSOR_DELAY_UI)
        onDispose {}
    }
}

// A safe call: the suggested undo keeps it (`cm?.unregisterNetworkCallback(cb)`).
@Composable
fun Nullable(cm: ConnectivityManager?) {
    DisposableEffect(cm) {
        val cb = ConnectivityManager.NetworkCallback()
        cm?.registerDefaultNetworkCallback(cb)
        onDispose {}
    }
}
