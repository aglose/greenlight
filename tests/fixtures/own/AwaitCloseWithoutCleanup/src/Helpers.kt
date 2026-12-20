package fixture.awaitclose5

import android.net.ConnectivityManager
import android.net.Network
import java.io.Closeable

// The project's cleanup helpers: the undo name is here, not where the flows are (HandOff.kt).
fun ConnectivityManager.NetworkCallback.detach(cm: ConnectivityManager) {
    cm.unregisterNetworkCallback(this)
}

fun release(cm: ConnectivityManager) = cm.unregisterNetworkCallback(ConnectivityManager.NetworkCallback())

class Registration(private val cm: ConnectivityManager, private val cb: ConnectivityManager.NetworkCallback) : Closeable {
    override fun close() = cm.unregisterNetworkCallback(cb)
}

open class SelfRemoving(private val cm: ConnectivityManager) : ConnectivityManager.NetworkCallback() {
    override fun onLost(network: Network) = cm.unregisterNetworkCallback(this)
}

class Holder {
    var stop: () -> Unit = {}
}
