package fixture.effectleak2

import android.net.ConnectivityManager
import android.net.Network
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.LifecycleOwner

// The undo names are in this file: every case here is silent.
@Composable
fun Cleaned(owner: LifecycleOwner, cm: ConnectivityManager) {
    // cleanup present
    DisposableEffect(owner) {
        val o = LifecycleEventObserver { _, _ -> }
        owner.lifecycle.addObserver(o)
        onDispose { owner.lifecycle.removeObserver(o) }
    }
    // a self-unregistering callback: the name is in the file
    DisposableEffect(cm) {
        cm.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onLost(n: Network) {
                cm.unregisterNetworkCallback(this)
            }
        })
        onDispose {}
    }
}
