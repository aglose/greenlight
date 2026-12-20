package fixture.registered5

import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.net.ConnectivityManager
import androidx.activity.ComponentActivity

// The cleanup is handed to the project's code (Helpers.kt): each case is silent.

// the lifecycle pair through an extension on the callback
class ExtensionPair : ComponentActivity() {
    private val cb = ConnectivityManager.NetworkCallback()

    override fun onStart() {
        super.onStart()
        val cm = getSystemService(ConnectivityManager::class.java)
        cm.registerDefaultNetworkCallback(cb)
    }

    override fun onStop() {
        cb.detach(getSystemService(ConnectivityManager::class.java))
        super.onStop()
    }
}

// `this` is the callback, and an extension of the project's is called on it implicitly
class ImplicitThis : ComponentActivity(), SensorEventListener {
    override fun onResume() {
        super.onResume()
        val sm = getSystemService(SensorManager::class.java)
        sm.registerListener(this, sm.getDefaultSensor(Sensor.TYPE_LIGHT), SensorManager.SENSOR_DELAY_UI)
    }

    override fun onPause() {
        stopListening(getSystemService(SensorManager::class.java))
        super.onPause()
    }

    override fun onSensorChanged(event: SensorEvent) {}
    override fun onAccuracyChanged(sensor: Sensor, accuracy: Int) {}
}

// the receiver is handed to the project's code
class ReceiverHandedOff : ComponentActivity() {
    override fun onStart() {
        super.onStart()
        val cm = getSystemService(ConnectivityManager::class.java)
        cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback())
        release(cm)
    }
}

// a lambda stored in a property hands the callback on
class StoredLambda : ComponentActivity() {
    private val cb = ConnectivityManager.NetworkCallback()
    private val stop = { cb.detach(getSystemService(ConnectivityManager::class.java)) }

    override fun onStart() {
        super.onStart()
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(cb)
    }

    override fun onStop() {
        stop()
        super.onStop()
    }
}

// a property delegated to `lazy`: made out of sight
class Lazy : ComponentActivity() {
    private val cb by lazy { ConnectivityManager.NetworkCallback() }

    override fun onStart() {
        super.onStart()
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(cb)
    }
}
