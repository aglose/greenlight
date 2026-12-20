// Silent: the callback is handed, through backticked names, to code that undoes the registration.
package fixtures.escaped16
import android.net.ConnectivityManager

import androidx.compose.runtime.*
private class Box { var owner: ConnectivityManager.NetworkCallback? = null }
@Composable fun Net(cm: ConnectivityManager) {
 val box = remember(cm) { Box() }
 DisposableEffect(cm) {
  val local = ConnectivityManager.NetworkCallback()
  cm.registerDefaultNetworkCallback(local)
  box.owner = `local`
  onDispose {}
 }
 DisposableEffect(cm) { onDispose { box.owner?.detach(`cm`) } }
}

