package fixture.awaitclose4

import android.net.ConnectivityManager
import android.net.Network
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow

@Suppress("AwaitCloseWithoutCleanup")
fun a(cm: ConnectivityManager): Flow<Network> = callbackFlow { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); awaitClose() }

@Suppress("greenlight:AwaitCloseWithoutCleanup")
fun b(cm: ConnectivityManager): Flow<Network> = callbackFlow { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); awaitClose() }

@Suppress("leaks")
fun c(cm: ConnectivityManager): Flow<Network> = callbackFlow { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); awaitClose() }

@Suppress("leaks:AwaitCloseWithoutCleanup")
fun d(cm: ConnectivityManager): Flow<Network> = callbackFlow { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); awaitClose() }

// Not suppressed: another tool's prefix.
@Suppress("detekt:AwaitCloseWithoutCleanup")
fun e(cm: ConnectivityManager): Flow<Network> = callbackFlow { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); awaitClose() }
