package fixture.registered5

import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.net.ConnectivityManager

// The project's cleanup helpers: the undo names are here, not where the classes are (HandOff.kt).
fun ConnectivityManager.NetworkCallback.detach(cm: ConnectivityManager) {
    cm.unregisterNetworkCallback(this)
}

fun SensorEventListener.stopListening(sm: SensorManager) = sm.unregisterListener(this)

fun release(cm: ConnectivityManager) = cm.unregisterNetworkCallback(ConnectivityManager.NetworkCallback())
