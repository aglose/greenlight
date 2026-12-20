package fixture.effectleak5

import android.net.ConnectivityManager
import android.net.Network
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember

// The cleanup is owned or handed elsewhere: each case is silent.
@Composable
fun SiblingEffect(cm: ConnectivityManager) {
    // an alias of a remembered callback that a sibling effect unregisters
    val outer = remember(cm) { ConnectivityManager.NetworkCallback() }
    DisposableEffect(cm) {
        val local = outer
        cm.registerDefaultNetworkCallback(local)
        onDispose {}
    }
    DisposableEffect(cm) { onDispose { outer.detach(cm) } }
}

@Composable
fun HandOffs(cm: ConnectivityManager) {
    // a project extension on the callback
    DisposableEffect(cm) {
        val cb = ConnectivityManager.NetworkCallback()
        cm.registerDefaultNetworkCallback(cb)
        cb.detach(cm)
        onDispose {}
    }
    // the callback object calls the project's extension on itself
    DisposableEffect(cm) {
        cm.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onLost(network: Network) = detach(cm)
        })
        onDispose {}
    }
    // a callback class of the project's may unregister itself
    DisposableEffect(cm) {
        cm.registerDefaultNetworkCallback(SelfRemoving(cm))
        onDispose {}
    }
}

@Composable
fun ReceiverHandedOff(cm: ConnectivityManager) {
    // the receiver is handed to the project's code
    DisposableEffect(cm) {
        cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback())
        onDispose {}
    }
    DisposableEffect(Unit) { onDispose { release(cm) } }
}
