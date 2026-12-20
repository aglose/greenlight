package fixture.effectleak4

import android.net.ConnectivityManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect

@Suppress("DisposableEffectWithoutUnregister")
@Composable
fun A(cm: ConnectivityManager) {
    DisposableEffect(cm) { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); onDispose {} }
}

@Suppress("greenlight:DisposableEffectWithoutUnregister")
@Composable
fun B(cm: ConnectivityManager) {
    DisposableEffect(cm) { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); onDispose {} }
}

@Suppress("leaks")
@Composable
fun C(cm: ConnectivityManager) {
    DisposableEffect(cm) { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); onDispose {} }
}

@Suppress("leaks:DisposableEffectWithoutUnregister")
@Composable
fun D(cm: ConnectivityManager) {
    DisposableEffect(cm) { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); onDispose {} }
}

// Not suppressed: another tool's prefix.
@Suppress("detekt:DisposableEffectWithoutUnregister")
@Composable
fun E(cm: ConnectivityManager) {
    DisposableEffect(cm) { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); onDispose {} }
}
