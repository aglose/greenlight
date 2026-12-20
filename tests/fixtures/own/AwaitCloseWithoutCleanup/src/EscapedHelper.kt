package fixtures.escaped15
import android.net.ConnectivityManager
fun ConnectivityManager.NetworkCallback.detach(cm:ConnectivityManager) { cm.unregisterNetworkCallback(this) }
fun kotlinx.coroutines.Job.cleanup(cb:ConnectivityManager.NetworkCallback, cm:ConnectivityManager) { invokeOnCompletion { cb.detach(cm) } }
