// Silent: the callback is handed, through backticked names, to code that undoes the registration.
package fixtures.escaped15
import android.net.ConnectivityManager

import kotlinx.coroutines.flow.*
import kotlinx.coroutines.channels.awaitClose
fun net(cm: ConnectivityManager): Flow<Int> = callbackFlow {
 val cb = ConnectivityManager.NetworkCallback()
 cm.registerDefaultNetworkCallback(cb)
 coroutineContext[kotlinx.coroutines.Job]!!.cleanup(`cb`, `cm`)
 awaitClose()
}

