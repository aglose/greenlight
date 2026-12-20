package fixture.effectleak5

import android.net.ConnectivityManager
import android.net.Network

// The project's cleanup helpers: the undo name is here, not where the effects are (HandOff.kt).
fun ConnectivityManager.NetworkCallback.detach(cm: ConnectivityManager) {
    cm.unregisterNetworkCallback(this)
}

fun release(cm: ConnectivityManager) = cm.unregisterNetworkCallback(ConnectivityManager.NetworkCallback())

open class SelfRemoving(private val cm: ConnectivityManager) : ConnectivityManager.NetworkCallback() {
    override fun onLost(network: Network) = cm.unregisterNetworkCallback(this)
}
