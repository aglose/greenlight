package fixtures.escaped17
import android.net.ConnectivityManager
fun ConnectivityManager.NetworkCallback.detach(cm:ConnectivityManager) { cm.unregisterNetworkCallback(this) }
