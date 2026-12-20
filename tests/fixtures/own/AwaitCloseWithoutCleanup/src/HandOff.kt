package fixture.awaitclose5

import android.net.ConnectivityManager
import android.net.Network
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow

// The cleanup is handed to the project's code (Helpers.kt): each case is silent.
fun handOffs(cm: ConnectivityManager, holder: Holder, shared: ConnectivityManager.NetworkCallback): List<Flow<Int>> = listOf(
    // a completion hook on the producer's job
    callbackFlow<Int> {
        val cb = ConnectivityManager.NetworkCallback()
        cm.registerDefaultNetworkCallback(cb)
        coroutineContext[Job]!!.invokeOnCompletion { cb.detach(cm) }
        awaitClose()
    },
    // a project extension on the callback, anywhere
    callbackFlow<Int> {
        val cb = ConnectivityManager.NetworkCallback()
        cm.registerDefaultNetworkCallback(cb)
        if (cm.isDefaultNetworkActive) cb.detach(cm)
        awaitClose()
    },
    // a lambda stored in a property
    callbackFlow<Int> {
        val cb = ConnectivityManager.NetworkCallback()
        cm.registerDefaultNetworkCallback(cb)
        holder.stop = { cb.detach(cm) }
        awaitClose()
    },
    // a Closeable of the project's, through `use`
    callbackFlow<Int> {
        val cb = ConnectivityManager.NetworkCallback()
        val registration = Registration(cm, cb)
        cm.registerDefaultNetworkCallback(cb)
        registration.use { awaitClose() }
    },
    // the receiver is handed to the project's code
    callbackFlow<Int> {
        cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback())
        release(cm)
        awaitClose()
    },
    // the callback object calls the project's extension on itself
    callbackFlow<Int> {
        cm.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onLost(network: Network) = detach(cm)
        })
        awaitClose()
    },
    // a callback class of the project's may unregister itself
    callbackFlow<Int> {
        cm.registerDefaultNetworkCallback(SelfRemoving(cm))
        awaitClose()
    },
    callbackFlow<Int> {
        cm.registerDefaultNetworkCallback(object : SelfRemoving(cm) {})
        awaitClose()
    },
    // an alias of a callback made elsewhere
    callbackFlow<Int> {
        val cb = shared
        cm.registerDefaultNetworkCallback(cb)
        awaitClose()
    },
)
