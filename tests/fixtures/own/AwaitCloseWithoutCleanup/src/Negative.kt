package fixture.awaitclose2

import android.net.ConnectivityManager
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow

// The unregister call is in this file: every case here is silent.
fun cleanedUp(cm: ConnectivityManager): List<Flow<Any>> = listOf(
    // cleanup present
    callbackFlow { val cb = ConnectivityManager.NetworkCallback(); cm.registerDefaultNetworkCallback(cb); awaitClose { cm.unregisterNetworkCallback(cb) } },
    // in finally
    callbackFlow { val cb = ConnectivityManager.NetworkCallback(); try { cm.registerDefaultNetworkCallback(cb); awaitClose() } finally { cm.unregisterNetworkCallback(cb) } },
    // invokeOnClose
    callbackFlow { val cb = ConnectivityManager.NetworkCallback(); cm.registerDefaultNetworkCallback(cb); invokeOnClose { cm.unregisterNetworkCallback(cb) }; awaitClose() },
)

// A function elsewhere in the file unregisters: the name is present (conservative).
fun leaky(cm: ConnectivityManager): Flow<Any> = callbackFlow { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); awaitClose() }
